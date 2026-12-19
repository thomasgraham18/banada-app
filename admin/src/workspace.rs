//! Editing the mock directory, for a visual editor: listing and saving games
//! and packs, and building one pack's file tree (folders, files dropped in).
//!
//! Safety rules, the same as everywhere else in this project:
//! * every name and relative path is validated (`is_safe_id`, `RelPath`)
//!   before it is joined onto a folder, so nothing can land outside the pack;
//! * links (symlinks/junctions) are never followed: every existing folder we
//!   walk through is checked with `symlink_metadata`;
//! * deletes stay inside one pack folder, and JSON files are written atomically.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use banada_core::manifest::{is_location_key, is_safe_id, RelPath};

use crate::{
    error::{AdminError, Result},
    publish::{to_json, write_atomic},
    scan::{
        default_kind, is_junk, is_link, link_error, location_folders, name_of, read_game_config, read_pack_config,
        sorted_entries, GameConfig, LocationConfig, PackConfig,
    },
};

// ----------------------------------------------------------- Workspace ---

/// The editor's working folder: `mock/` (the packs), `site/` (what is
/// served) and `build/` (a scratch site for trying things out).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub root: PathBuf,
}

impl Workspace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Workspace { root: root.into() }
    }
    pub fn mock(&self) -> PathBuf {
        self.root.join("mock")
    }
    pub fn site(&self) -> PathBuf {
        self.root.join("site")
    }
    pub fn build(&self) -> PathBuf {
        self.root.join("build")
    }
    /// Create the three folders (fine if they already exist).
    pub fn init(&self) -> Result<()> {
        for dir in [self.mock(), self.site(), self.build()] {
            fs::create_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
        }
        Ok(())
    }
}

/// One game folder and its packs, as the editor shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct GameDoc {
    pub slug: String,
    pub config: GameConfig,
    pub packs: Vec<PackDoc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackDoc {
    pub id: String,
    pub config: PackConfig,
}

// ------------------------------------------------------------- Helpers ---

fn invalid(msg: impl Into<String>) -> AdminError {
    AdminError::Invalid(msg.into())
}

fn check_id(kind: &str, id: &str) -> Result<()> {
    if is_safe_id(id) {
        Ok(())
    } else {
        Err(invalid(format!(
            "{kind} id `{id}`: ids may only use letters, digits, `-` and `_` (up to 64 characters)"
        )))
    }
}

/// Metadata of `path` without following links: `None` if nothing is there,
/// an error if it's a link.
fn existing(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(md) if is_link(&md) => Err(link_error(path)),
        Ok(md) => Ok(Some(md)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AdminError::io(path, e)),
    }
}

/// `path` must be a real folder (not a link, not a file).
fn require_dir(path: &Path) -> Result<()> {
    match existing(path)? {
        Some(md) if md.is_dir() => Ok(()),
        Some(_) => Err(invalid(format!("`{}` is a file, not a folder", path.display()))),
        None => Err(invalid(format!("folder `{}` doesn't exist", path.display()))),
    }
}

fn save_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    existing(path)?; // refuse to write through a link
    write_atomic(path, &to_json(value))
}

// ------------------------------------------------------- Games & packs ---

/// Lenient listing for the UI: no hashing, no file validation. Folders whose
/// names aren't valid ids are skipped; a game without game.json is named after
/// its folder; a
/// pack folder without pack.json gets `PackConfig::default()`. Malformed JSON
/// is an `AdminError::Json` naming the file. Sorted by slug / id (ignoring case).
pub fn load_games(mock: &Path) -> Result<Vec<GameDoc>> {
    let mut games = Vec::new();
    for (game_dir, md) in sorted_entries(mock)? {
        if is_link(&md) {
            return Err(link_error(&game_dir));
        }
        if !md.is_dir() {
            continue;
        }
        let Ok(slug) = name_of(&game_dir) else { continue };
        if !is_safe_id(&slug) {
            continue;
        }
        let config = read_game_config(&game_dir, &slug)?;

        let mut packs = Vec::new();
        for (pack_dir, md) in sorted_entries(&game_dir)? {
            if is_link(&md) {
                return Err(link_error(&pack_dir));
            }
            if !md.is_dir() {
                continue;
            }
            let Ok(id) = name_of(&pack_dir) else { continue };
            if !is_safe_id(&id) {
                continue;
            }
            packs.push(PackDoc {
                config: read_pack_config(&pack_dir)?,
                id,
            });
        }
        games.push(GameDoc { slug, config, packs });
    }
    Ok(games)
}

/// Write `<mock>/<slug>/game.json`, creating the game folder if needed.
pub fn save_game(mock: &Path, slug: &str, config: &GameConfig) -> Result<()> {
    check_id("game", slug)?;
    let dir = mock.join(slug);
    if existing(&dir)?.is_none() {
        fs::create_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
    }
    require_dir(&dir)?;
    save_json(&dir.join("game.json"), config)
}

/// Write `<mock>/<game>/<pack>/pack.json`, creating the pack folder if needed.
/// A new pack's id must not be used by any other pack in any game (ignoring
/// case): it names the install record on the player's PC.
pub fn save_pack(mock: &Path, game_slug: &str, pack_id: &str, config: &PackConfig) -> Result<()> {
    check_id("game", game_slug)?;
    check_id("pack", pack_id)?;
    let game_dir = mock.join(game_slug);
    if existing(&game_dir)?.is_none() {
        fs::create_dir_all(&game_dir).map_err(|e| AdminError::io(&game_dir, e))?;
    }
    require_dir(&game_dir)?;

    // Look for the exact name: on Windows `exists()` would also match "ALPHA".
    let pack_dir = game_dir.join(pack_id);
    let creating = !sorted_entries(&game_dir)?
        .iter()
        .any(|(p, md)| md.is_dir() && p.file_name() == Some(std::ffi::OsStr::new(pack_id)));
    if creating {
        if let Some(other_game) = find_pack(mock, pack_id)? {
            return Err(invalid(format!(
                "pack id `{pack_id}` is already used in game `{other_game}`; pack ids must be unique across all games"
            )));
        }
        fs::create_dir(&pack_dir).map_err(|e| AdminError::io(&pack_dir, e))?;
    }
    require_dir(&pack_dir)?;
    save_json(&pack_dir.join("pack.json"), config)
}

/// The game folder holding a pack with this id (ignoring case), if any.
fn find_pack(mock: &Path, pack_id: &str) -> Result<Option<String>> {
    for (game_dir, md) in sorted_entries(mock)? {
        if !md.is_dir() || is_link(&md) {
            continue;
        }
        for (pack_dir, md) in sorted_entries(&game_dir)? {
            let name = pack_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if md.is_dir() && name.eq_ignore_ascii_case(pack_id) {
                return Ok(Some(name_of(&game_dir).unwrap_or_default()));
            }
        }
    }
    Ok(None)
}

/// Rename a game folder. The caller only allows this for games that aren't
/// published (published manifests name the game id). Refuses if `new` exists.
pub fn rename_game(mock: &Path, old: &str, new: &str) -> Result<()> {
    check_id("game", old)?;
    check_id("game", new)?;
    if old == new {
        return Ok(());
    }
    let from = mock.join(old);
    let to = mock.join(new);
    require_dir(&from)?;
    // A change of capitals only is fine (on Windows `to` "exists": it's `from`).
    if !old.eq_ignore_ascii_case(new) && existing(&to)?.is_some() {
        return Err(invalid(format!("can't rename `{old}` to `{new}`: `{new}` already exists")));
    }
    fs::rename(&from, &to).map_err(|e| AdminError::io(&from, e))
}

/// Delete a game folder with all its packs and everything in them.
/// (Its packs stay on the site until `publish::unpublish` takes them off.)
pub fn delete_game(mock: &Path, slug: &str) -> Result<()> {
    check_id("game", slug)?;
    let dir = mock.join(slug);
    require_dir(&dir)?;
    // remove_dir_all removes links it finds inside without following them.
    fs::remove_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))
}

/// Delete a pack folder and everything in it.
pub fn delete_pack(mock: &Path, game_slug: &str, pack_id: &str) -> Result<()> {
    check_id("game", game_slug)?;
    check_id("pack", pack_id)?;
    let game_dir = mock.join(game_slug);
    let pack_dir = game_dir.join(pack_id);
    require_dir(&game_dir)?;
    require_dir(&pack_dir)?;
    // remove_dir_all removes links it finds inside without following them.
    fs::remove_dir_all(&pack_dir).map_err(|e| AdminError::io(&pack_dir, e))
}

// ----------------------------------------------------------- Downloads ---

/// The folder in `mock/` that holds every download ("files") pack. Mod packs
/// live in a folder per game; download packs belong to no game.
pub const DOWNLOADS_FOLDER: &str = "downloads";

/// What `move_download_packs` did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MoveReport {
    /// Pack ids moved into `downloads/`.
    pub moved: Vec<String>,
    /// Packs left where they are, with the reason (nothing was changed for them).
    pub skipped: Vec<(String, String)>,
}

/// Move every download pack that sits in a game's folder into
/// `mock/downloads/`, the layout the editor now uses. Only the folder moves
/// (one rename, on the same disk): the pack id, pack.json and every file stay
/// exactly as they are, so what is published doesn't change. A pack whose
/// name is already taken in `downloads/`, or that isn't a plain folder, is
/// left where it is and listed in `skipped`. The game folders are kept, even
/// if this empties them. `downloads/game.json` is created if missing.
pub fn move_download_packs(mock: &Path) -> Result<MoveReport> {
    let mut report = MoveReport::default();
    let mut to_move = Vec::new();
    for game in load_games(mock)? {
        if game.slug.eq_ignore_ascii_case(DOWNLOADS_FOLDER) {
            continue;
        }
        for pack in game.packs {
            if pack.config.experience == crate::Experience::Files {
                to_move.push((game.slug.clone(), game.config.clone(), pack.id, pack.config));
            }
        }
    }
    if to_move.is_empty() {
        return Ok(report);
    }
    let target = mock.join(DOWNLOADS_FOLDER);
    match existing(&target)? {
        None => fs::create_dir(&target).map_err(|e| AdminError::io(&target, e))?,
        Some(md) if md.is_dir() => {}
        Some(_) => return Err(invalid(format!("`{}` is a file; it should be a folder", target.display()))),
    }
    if existing(&target.join("game.json"))?.is_none() {
        save_json(&target.join("game.json"), &GameConfig { name: "Downloads".into(), ..Default::default() })?;
    }
    for (game, game_config, id, mut config) in to_move {
        let from = mock.join(&game).join(&id);
        let to = target.join(&id);
        // Taken under any spelling (Windows ignores case).
        let taken = sorted_entries(&target)?
            .iter()
            .any(|(p, _)| name_of(p).is_ok_and(|n| n.eq_ignore_ascii_case(&id)));
        if taken {
            report.skipped.push((id, format!("Downloads already has something called `{}`", to.display())));
            continue;
        }
        if let Err(e) = require_dir(&from) {
            report.skipped.push((id, e.to_string()));
            continue;
        }
        // A folder without settings in pack.json takes them from its game
        // (an old game's Steam details for GAME). Write those into pack.json
        // first, so the pack installs exactly as before and isn't republished.
        let mut pinned = false;
        for folder in location_folders(&from, &id)? {
            let effective = config.effective_location(&folder, &game_config);
            if config.location(&folder).is_none() && effective != LocationConfig::new(default_kind(&folder)) {
                config.locations.insert(folder, effective);
                pinned = true;
            }
        }
        if pinned {
            if let Err(e) = save_json(&from.join("pack.json"), &config) {
                report.skipped.push((id, e.to_string()));
                continue;
            }
        }
        match fs::rename(&from, &to) {
            Ok(()) => report.moved.push(id),
            Err(e) => report.skipped.push((id, AdminError::io(&from, e).to_string())),
        }
    }
    Ok(report)
}

// ------------------------------------------------------------- Builder ---

/// One file in a pack's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileItem {
    pub name: String,
    pub size: u64,
    /// Where it was added from (from pack.json `sources`), if known.
    pub source: Option<String>,
}

/// A folder in a pack's tree. Folders and files are sorted by name, ignoring case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirNode {
    pub name: String,
    pub dirs: Vec<DirNode>,
    pub files: Vec<FileItem>,
}

impl DirNode {
    fn empty(name: &str) -> Self {
        DirNode {
            name: name.to_owned(),
            dirs: Vec::new(),
            files: Vec::new(),
        }
    }

    /// Files in this folder and all folders below it.
    pub fn file_count(&self) -> usize {
        self.files.len() + self.dirs.iter().map(DirNode::file_count).sum::<usize>()
    }

    /// Folders below this one, at any depth (not counting itself).
    pub fn dir_count(&self) -> usize {
        self.dirs.len() + self.dirs.iter().map(DirNode::dir_count).sum::<usize>()
    }
}

/// A pack's files, one node per location (a top-level folder of the pack,
/// or a location pack.json describes whose folder doesn't exist yet), sorted
/// by name ignoring case. `node.name` is the location's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackTree {
    pub locations: Vec<DirNode>,
}

/// `location` must be usable as a location name (a single folder name).
fn check_location(location: &str) -> Result<()> {
    if is_location_key(location) {
        Ok(())
    } else {
        Err(invalid(format!(
            "`{location}` can't be a location name: use a plain folder name without slashes"
        )))
    }
}

/// Split a pack-relative path ("" or "Data/SKSE") into validated components.
fn parts(rel: &str) -> Result<Vec<&str>> {
    if rel.is_empty() {
        return Ok(Vec::new());
    }
    RelPath::new(rel).map_err(AdminError::Invalid)?;
    Ok(rel.split('/').collect())
}

/// `name` must be a single valid file or folder name.
fn check_name(name: &str) -> Result<()> {
    if name.contains('/') || name.contains('\\') {
        return Err(invalid(format!("`{name}` must be a single name, without slashes")));
    }
    RelPath::new(name).map(drop).map_err(AdminError::Invalid)
}

/// `<pack_dir>/<location>/<parts...>`, checking that the pack folder is real
/// and that nothing which already exists along the way is a link. The end
/// (and folders before it) may not exist yet.
fn locate(pack_dir: &Path, location: &str, parts: &[&str]) -> Result<PathBuf> {
    check_location(location)?;
    require_dir(pack_dir)?;
    let mut path = pack_dir.join(location);
    existing(&path)?;
    for part in parts {
        path.push(part);
        existing(&path)?;
    }
    Ok(path)
}

/// The key used in pack.json `sources`: "GAME" or "GAME/Data/x.ini".
fn source_key(location: &str, rel: &str) -> String {
    if rel.is_empty() {
        location.to_owned()
    } else {
        format!("{location}/{rel}")
    }
}

/// Is `key` the same as `prefix`, or inside it? (Ignores ASCII case, like Windows mostly does.)
fn is_under(key: &str, prefix: &str) -> bool {
    key.len() >= prefix.len()
        && key.is_char_boundary(prefix.len())
        && key[..prefix.len()].eq_ignore_ascii_case(prefix)
        && (key.len() == prefix.len() || key[prefix.len()..].starts_with('/'))
}

/// Save pack.json only if `sources` really changed.
fn save_if_changed(pack_dir: &Path, config: &PackConfig, before: &BTreeMap<String, String>) -> Result<()> {
    if config.sources != *before {
        save_json(&pack_dir.join("pack.json"), config)?;
    }
    Ok(())
}

/// Read one pack's file tree. pack.json and junk files are left out; links are an error.
pub fn read_tree(pack_dir: &Path) -> Result<PackTree> {
    require_dir(pack_dir)?;
    let config = read_pack_config(pack_dir)?;
    // Look sources up ignoring case: the folders on disk may be spelled differently.
    let sources: HashMap<String, String> =
        config.sources.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect();

    let id = name_of(pack_dir)?;
    let folders = location_folders(pack_dir, &id)?;
    let mut locations = Vec::new();
    for folder in &folders {
        locations.push(read_node(&pack_dir.join(folder), folder.clone(), folder, &sources)?);
    }
    for key in config.locations.keys() {
        if !folders.iter().any(|f| f.eq_ignore_ascii_case(key)) {
            locations.push(DirNode::empty(key));
        }
    }
    locations.sort_by_key(|n| n.name.to_lowercase());
    Ok(PackTree { locations })
}

/// Add a location: make its folder (fine if it exists) and store its
/// settings in pack.json. `None` stores nothing: the folder's name then
/// decides (see `default_kind`).
pub fn add_location(pack_dir: &Path, location: &str, settings: Option<LocationConfig>) -> Result<()> {
    check_location(location)?;
    let mut config = read_pack_config(pack_dir)?;
    if let Some(other) = config.locations.keys().find(|k| k.eq_ignore_ascii_case(location) && *k != location) {
        return Err(invalid(format!("there is already a location called `{other}`")));
    }
    let dir = locate(pack_dir, location, &[])?;
    match existing(&dir)? {
        Some(md) if md.is_dir() => {}
        Some(_) => return Err(invalid(format!("`{}` is a file, not a folder", dir.display()))),
        None => fs::create_dir(&dir).map_err(|e| AdminError::io(&dir, e))?,
    }
    if let Some(settings) = settings {
        config.locations.insert(location.to_owned(), settings);
        save_json(&pack_dir.join("pack.json"), &config)?;
    }
    Ok(())
}

/// Store (or with `None`, forget) a location's settings, keeping its files.
pub fn set_location(pack_dir: &Path, location: &str, settings: Option<LocationConfig>) -> Result<()> {
    check_location(location)?;
    require_dir(pack_dir)?;
    let mut config = read_pack_config(pack_dir)?;
    config.locations.retain(|k, _| !k.eq_ignore_ascii_case(location));
    if let Some(settings) = settings {
        config.locations.insert(location.to_owned(), settings);
    }
    save_json(&pack_dir.join("pack.json"), &config)
}

/// Rename a location: its folder, its settings and its files' `sources`.
pub fn rename_location(pack_dir: &Path, old: &str, new: &str) -> Result<()> {
    check_location(old)?;
    check_location(new)?;
    if old == new {
        return Ok(());
    }
    let mut config = read_pack_config(pack_dir)?;
    let from = locate(pack_dir, old, &[])?;
    let to = locate(pack_dir, new, &[])?;
    if !old.eq_ignore_ascii_case(new)
        && (existing(&to)?.is_some() || config.locations.keys().any(|k| k.eq_ignore_ascii_case(new)))
    {
        return Err(invalid(format!("there is already a location called `{new}`")));
    }
    if existing(&from)?.is_some() {
        fs::rename(&from, &to).map_err(|e| AdminError::io(&from, e))?;
    }
    // Keep the settings the folder had, even ones only implied by its old name.
    let settings = config
        .locations
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(old))
        .map(|(k, v)| (k.clone(), v.clone()));
    match settings {
        Some((key, v)) => {
            config.locations.remove(&key);
            config.locations.insert(new.to_owned(), v);
        }
        None if default_kind(old) != default_kind(new) => {
            config.locations.insert(new.to_owned(), LocationConfig::new(default_kind(old)));
        }
        None => {}
    }
    config.sources = config
        .sources
        .iter()
        .map(|(k, v)| {
            let key = if is_under(k, old) { format!("{new}{}", &k[old.len()..]) } else { k.clone() };
            (key, v.clone())
        })
        .collect();
    save_json(&pack_dir.join("pack.json"), &config)
}

/// Remove a location: its folder with every file in it, and its settings.
pub fn delete_location(pack_dir: &Path, location: &str) -> Result<()> {
    let dir = locate(pack_dir, location, &[])?;
    let mut config = read_pack_config(pack_dir)?;
    match existing(&dir)? {
        Some(md) if md.is_dir() => fs::remove_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?,
        Some(_) => return Err(invalid(format!("`{}` is a file, not a folder", dir.display()))),
        None => {}
    }
    config.locations.retain(|k, _| !k.eq_ignore_ascii_case(location));
    config.sources.retain(|k, _| !is_under(k, location));
    save_json(&pack_dir.join("pack.json"), &config)
}

fn read_node(dir: &Path, name: String, key: &str, sources: &HashMap<String, String>) -> Result<DirNode> {
    let mut node = DirNode::empty(&name);
    for (path, md) in sorted_entries(dir)? {
        if is_link(&md) {
            return Err(link_error(&path));
        }
        let child = name_of(&path)?;
        let child_key = format!("{key}/{child}");
        if md.is_dir() {
            node.dirs.push(read_node(&path, child, &child_key, sources)?);
        } else if md.is_file() && !is_junk(&child) {
            node.files.push(FileItem {
                source: sources.get(&child_key.to_lowercase()).cloned(),
                size: md.len(),
                name: child,
            });
        }
    }
    Ok(node)
}

/// The folder `parent` inside a location, ready to receive things: "" is the
/// location folder itself (created if missing); anything else must already exist.
fn target_folder(pack_dir: &Path, location: &str, parent: &str) -> Result<PathBuf> {
    let parent_parts = parts(parent)?;
    let dir = locate(pack_dir, location, &parent_parts)?;
    match existing(&dir)? {
        Some(md) if md.is_dir() => Ok(dir),
        Some(_) => Err(invalid(format!("`{}` is a file, not a folder", dir.display()))),
        None if parent_parts.is_empty() => {
            fs::create_dir(&dir).map_err(|e| AdminError::io(&dir, e))?;
            Ok(dir)
        }
        None => Err(invalid(format!("folder `{}` doesn't exist in {}", parent, location))),
    }
}

/// Make a new empty folder `name` inside `parent` ("" for the location folder).
pub fn add_folder(pack_dir: &Path, location: &str, parent: &str, name: &str) -> Result<()> {
    check_name(name)?;
    let dir = target_folder(pack_dir, location, parent)?.join(name);
    if existing(&dir)?.is_some() {
        return Err(invalid(format!("`{}` already exists", dir.display())));
    }
    fs::create_dir(&dir).map_err(|e| AdminError::io(&dir, e))
}

/// Rename the folder at `path` (e.g. "Data/SKSE"; a location folder itself
/// is renamed with `rename_location`). Its files' `sources` entries follow it.
pub fn rename_folder(pack_dir: &Path, location: &str, path: &str, new_name: &str) -> Result<()> {
    if path.is_empty() {
        return Err(invalid("a location folder can't be renamed here; use rename_location"));
    }
    check_name(new_name)?;
    let old_parts = parts(path)?;
    let mut config = read_pack_config(pack_dir)?; // a broken pack.json stops us before any change
    let from = locate(pack_dir, location, &old_parts)?;
    match existing(&from)? {
        Some(md) if md.is_dir() => {}
        _ => return Err(invalid(format!("folder `{path}` doesn't exist in {}", location))),
    }
    let old_name = old_parts[old_parts.len() - 1];
    if old_name == new_name {
        return Ok(());
    }
    let to = from.with_file_name(new_name);
    if !old_name.eq_ignore_ascii_case(new_name) && existing(&to)?.is_some() {
        return Err(invalid(format!("`{}` already exists", to.display())));
    }
    fs::rename(&from, &to).map_err(|e| AdminError::io(&from, e))?;

    let mut new_parts = old_parts[..old_parts.len() - 1].to_vec();
    new_parts.push(new_name);
    let old_prefix = source_key(location, path);
    let new_prefix = source_key(location, &new_parts.join("/"));
    let before = config.sources.clone();
    config.sources = before
        .iter()
        .map(|(k, v)| {
            let key = if is_under(k, &old_prefix) {
                format!("{new_prefix}{}", &k[old_prefix.len()..])
            } else {
                k.clone()
            };
            (key, v.clone())
        })
        .collect();
    save_if_changed(pack_dir, &config, &before)
}

/// Delete the folder at `path` with everything in it. `path` "" empties the
/// whole location folder (the folder itself is kept).
pub fn delete_folder(pack_dir: &Path, location: &str, path: &str) -> Result<()> {
    let p = parts(path)?;
    let mut config = read_pack_config(pack_dir)?;
    let dir = locate(pack_dir, location, &p)?;
    match existing(&dir)? {
        Some(md) if md.is_dir() => {}
        Some(_) => return Err(invalid(format!("`{}` is a file, not a folder", dir.display()))),
        None if path.is_empty() => return Ok(()), // nothing to empty
        None => return Err(invalid(format!("folder `{path}` doesn't exist in {}", location))),
    }
    if path.is_empty() {
        for (child, md) in sorted_entries(&dir)? {
            let removed = if is_link(&md) {
                // Remove the link itself, never what it points to.
                fs::remove_dir(&child).or_else(|_| fs::remove_file(&child))
            } else if md.is_dir() {
                fs::remove_dir_all(&child)
            } else {
                fs::remove_file(&child)
            };
            removed.map_err(|e| AdminError::io(&child, e))?;
        }
    } else {
        fs::remove_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
    }
    let before = config.sources.clone();
    let prefix = source_key(location, path);
    config.sources.retain(|k, _| !is_under(k, &prefix));
    save_if_changed(pack_dir, &config, &before)
}

/// Delete one file, e.g. `path` = "Data/x.ini".
pub fn remove_file(pack_dir: &Path, location: &str, path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(invalid("no file given"));
    }
    let p = parts(path)?;
    let mut config = read_pack_config(pack_dir)?;
    let file = locate(pack_dir, location, &p)?;
    match existing(&file)? {
        Some(md) if md.is_file() => {}
        _ => return Err(invalid(format!("file `{path}` doesn't exist in {}", location))),
    }
    fs::remove_file(&file).map_err(|e| AdminError::io(&file, e))?;
    let before = config.sources.clone();
    let key = source_key(location, path);
    config.sources.retain(|k, _| !k.eq_ignore_ascii_case(&key));
    save_if_changed(pack_dir, &config, &before)
}

/// Progress of `add_paths`, sent after each file is copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyProgress {
    pub copied_files: usize,
    pub total_files: usize,
    /// Pack-relative path of the file just copied ("GAME/Data/x.ini").
    pub file: String,
}

/// Copy files and folders (e.g. dropped from Explorer) into `parent` inside
/// a location. A folder is copied whole, keeping its name and structure. A file
/// with the same name is replaced. Returns the pack-relative paths added.
///
/// Everything is checked before anything is copied: links, names Windows or
/// the client wouldn't accept, missing sources, clashes with existing folders.
/// Junk files (Thumbs.db, ...) are skipped. Where each file came from is
/// recorded in pack.json `sources`.
pub fn add_paths(
    pack_dir: &Path,
    location: &str,
    parent: &str,
    sources: &[PathBuf],
    on_progress: &dyn Fn(CopyProgress),
) -> Result<Vec<String>> {
    let parent_parts = parts(parent)?;
    let mut config = read_pack_config(pack_dir)?;

    // 0. Adding something from inside the pack to itself would read files we
    //    have already overwritten, so it is refused.
    let pack_real = fs::canonicalize(pack_dir).map_err(|e| AdminError::io(pack_dir, e))?;
    for source in sources {
        if let Ok(real) = fs::canonicalize(source) {
            if real.starts_with(&pack_real) {
                return Err(invalid(format!(
                    "`{}` is already inside this pack; add files from outside it",
                    source.display()
                )));
            }
        }
    }

    // 1. Walk every source and decide where each file goes.
    let mut plan: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for source in sources {
        collect(source, &mut Vec::new(), &mut plan)?;
    }
    let mut seen = HashSet::new();
    let mut planned = Vec::with_capacity(plan.len());
    for (source, rel) in plan {
        let mut all: Vec<&str> = parent_parts.clone();
        all.extend(rel.iter().map(String::as_str));
        let rel_path = all.join("/");
        RelPath::new(rel_path.as_str()).map_err(AdminError::Invalid)?;
        if !seen.insert(rel_path.to_lowercase()) {
            return Err(invalid(format!("two of the added files would both be saved as `{rel_path}`")));
        }
        planned.push((source, rel_path));
    }

    // 2. Check every destination before touching anything.
    if !parent_parts.is_empty() {
        match existing(&locate(pack_dir, location, &parent_parts)?)? {
            Some(md) if md.is_dir() => {}
            _ => return Err(invalid(format!("folder `{parent}` doesn't exist in {}", location))),
        }
    }
    for (_, rel_path) in &planned {
        check_destination(pack_dir, location, rel_path)?;
    }
    if planned.is_empty() {
        return Ok(Vec::new());
    }

    // 3. Copy. Files already copied are recorded even if a later one fails.
    target_folder(pack_dir, location, parent)?;
    let before = config.sources.clone();
    let total = planned.len();
    let mut added = Vec::with_capacity(total);
    let mut failure = None;
    for (source, rel_path) in &planned {
        if let Err(e) = copy_one(pack_dir, location, source, rel_path) {
            failure = Some(e);
            break;
        }
        let key = source_key(location, rel_path);
        config.sources.retain(|k, _| !k.eq_ignore_ascii_case(&key));
        config.sources.insert(key.clone(), source.to_string_lossy().into_owned());
        added.push(key.clone());
        on_progress(CopyProgress {
            copied_files: added.len(),
            total_files: total,
            file: key,
        });
    }
    save_if_changed(pack_dir, &config, &before)?;
    match failure {
        Some(e) => Err(e),
        None => Ok(added),
    }
}

/// Add `source` (a file, or a folder walked recursively) to `out` as
/// (source path, components below the drop folder).
fn collect(source: &Path, rel: &mut Vec<String>, out: &mut Vec<(PathBuf, Vec<String>)>) -> Result<()> {
    let md = match fs::symlink_metadata(source) {
        Ok(md) => md,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(invalid(format!("`{}` doesn't exist", source.display())))
        }
        Err(e) => return Err(AdminError::io(source, e)),
    };
    if is_link(&md) {
        return Err(link_error(source));
    }
    let name = name_of(source)?;
    if md.is_file() && is_junk(&name) {
        return Ok(());
    }
    check_name(&name).map_err(|e| invalid(format!("can't add `{}`: {e}", source.display())))?;
    rel.push(name);
    if md.is_file() {
        out.push((source.to_path_buf(), rel.clone()));
    } else if md.is_dir() {
        for (child, _) in sorted_entries(source)? {
            collect(&child, rel, out)?;
        }
    } else {
        return Err(invalid(format!("`{}` is not a file or folder", source.display())));
    }
    rel.pop();
    Ok(())
}

/// The destination of `rel_path` inside a location: every part of it that exists
/// must be a real folder (not a link, not a file), and the file itself, if
/// there, must be a file (it gets replaced).
fn check_destination(pack_dir: &Path, location: &str, rel_path: &str) -> Result<PathBuf> {
    let p = parts(rel_path)?;
    require_dir(pack_dir)?;
    let mut path = pack_dir.join(location);
    let dest = p.iter().fold(path.clone(), |acc, part| acc.join(part));
    // Index 0 is the location folder, then one index per component; the file is last.
    let last = p.len();
    for (i, part) in std::iter::once(location).chain(p.iter().copied()).enumerate() {
        if i > 0 {
            path.push(part);
        }
        match existing(&path)? {
            None => break, // nothing below exists either
            Some(md) if i == last && md.is_dir() => {
                return Err(invalid(format!("can't add `{rel_path}`: a folder with that name is already there")))
            }
            Some(md) if i < last && !md.is_dir() => {
                return Err(invalid(format!("can't add `{rel_path}`: `{}` is a file, not a folder", path.display())))
            }
            Some(_) => {}
        }
    }
    Ok(dest)
}

/// Copy one file into place via `<name>.part` and a rename.
fn copy_one(pack_dir: &Path, location: &str, source: &Path, rel_path: &str) -> Result<()> {
    // Check again right before writing, in case something changed meanwhile.
    let dest = check_destination(pack_dir, location, rel_path)?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(|e| AdminError::io(dir, e))?;
    }
    let mut part_name = dest.file_name().unwrap_or_default().to_os_string();
    part_name.push(".part");
    let part = dest.with_file_name(part_name);
    // Never reuse a name that is already there: it could be one of the pack's own
    // files (which we'd destroy) or a link (which fs::copy would follow).
    if existing(&part)?.is_some() {
        return Err(invalid(format!(
            "`{}` is in the way of copying `{rel_path}`; rename or remove it first",
            part.display()
        )));
    }
    if let Err(e) = fs::copy(source, &part) {
        let _ = fs::remove_file(&part);
        return Err(AdminError::io(source, e));
    }
    // fs::copy keeps a read-only flag, which would stop a later replacement
    // of this file; packs are ours to manage, so clear it.
    clear_readonly(&part);
    clear_readonly(&dest);
    fs::rename(&part, &dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        AdminError::io(&dest, e)
    })
}

/// Clear the read-only flag if the file exists (errors are ignored: if it
/// can't be cleared, the rename that follows reports the real problem).
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    if let Ok(md) = fs::metadata(path) {
        let mut perms = md.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

// --------------------------------------------------------------- Tests ---

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::manifest::Detection;
    use std::cell::RefCell;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-admin-ws-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn game(name: &str) -> GameConfig {
        GameConfig {
            name: name.into(),
            detection: Some(Detection {
                steam_appid: Some(480),
                gog_id: None,
                epic_app_name: None,
                validation_exe: RelPath::new("Game.exe").unwrap(),
                picker_hint: "Pick it.".into(),
            }),
            ..Default::default()
        }
    }

    #[cfg(windows)]
    fn junction(link: &Path, target: &Path) {
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink failed: {}", String::from_utf8_lossy(&out.stdout));
    }

    fn is_invalid(r: Result<impl std::fmt::Debug>) -> bool {
        matches!(r, Err(AdminError::Invalid(_)))
    }

    /// A pack folder inside a workspace, plus the workspace.
    fn pack(dir: &Dir) -> (Workspace, PathBuf) {
        let ws = Workspace::new(dir.0.join("ws"));
        ws.init().unwrap();
        save_game(&ws.mock(), "g", &game("G")).unwrap();
        save_pack(&ws.mock(), "g", "p", &PackConfig::default()).unwrap();
        // Backslashes only: `mklink` (used by the link tests) doesn't accept `/`.
        let p = ws.mock().join("g").join("p");
        (ws, p)
    }

    #[test]
    fn games_and_packs_round_trip() {
        let dir = Dir::new("games");
        let ws = Workspace::new(&dir.0);
        ws.init().unwrap();
        assert!(ws.mock().is_dir() && ws.site().is_dir() && ws.build().is_dir());
        let mock = ws.mock();

        save_game(&mock, "zeta", &game("Zeta")).unwrap();
        save_game(&mock, "Alpha", &game("Alpha")).unwrap();
        let cfg = PackConfig {
            description: "d".into(),
            draft: true,
            ..Default::default()
        };
        save_pack(&mock, "zeta", "b-pack", &cfg).unwrap();
        save_pack(&mock, "zeta", "A-pack", &PackConfig::default()).unwrap();
        fs::create_dir_all(mock.join("zeta/bare")).unwrap(); // no pack.json
        fs::create_dir_all(mock.join("no-config")).unwrap(); // no game.json: named after the folder
        assert!(fs::read_to_string(mock.join("zeta/game.json")).unwrap().ends_with("}\n"));

        let games = load_games(&mock).unwrap();
        let slugs: Vec<_> = games.iter().map(|g| g.slug.as_str()).collect();
        assert_eq!(slugs, ["Alpha", "no-config", "zeta"]);
        assert_eq!(games[1].config.name, "no-config");
        fs::remove_dir(mock.join("no-config")).unwrap();
        let games = load_games(&mock).unwrap();
        assert_eq!(games[1].config, game("Zeta"));
        let ids: Vec<_> = games[1].packs.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["A-pack", "b-pack", "bare"]);
        assert_eq!(games[1].packs[1].config, cfg);
        assert_eq!(games[1].packs[2].config, PackConfig::default());

        // Saving an existing pack again is fine; a new one can't reuse an id.
        save_pack(&mock, "zeta", "b-pack", &PackConfig::default()).unwrap();
        assert!(is_invalid(save_pack(&mock, "Alpha", "B-PACK", &PackConfig::default())));
        assert!(is_invalid(save_pack(&mock, "Alpha", "bad id", &PackConfig::default())));
        assert!(is_invalid(save_game(&mock, "../evil", &game("x"))));

        // Broken JSON names the file.
        write(&mock.join("zeta/bare/pack.json"), "{ nope");
        match load_games(&mock) {
            Err(AdminError::Json { what, .. }) => assert!(what.contains("pack.json"), "{what}"),
            other => panic!("expected a JSON error, got {other:?}"),
        }
        fs::remove_file(mock.join("zeta/bare/pack.json")).unwrap();

        // Rename and delete.
        assert!(is_invalid(rename_game(&mock, "zeta", "Alpha")));
        rename_game(&mock, "zeta", "omega").unwrap();
        rename_game(&mock, "Alpha", "alpha").unwrap(); // capitals only
        let slugs: Vec<_> = load_games(&mock).unwrap().into_iter().map(|g| g.slug).collect();
        assert_eq!(slugs, ["alpha", "omega"]);
        delete_pack(&mock, "omega", "b-pack").unwrap();
        assert!(!mock.join("omega/b-pack").exists());
        assert!(is_invalid(delete_pack(&mock, "omega", "b-pack")));
        assert!(is_invalid(delete_pack(&mock, "omega", "..")));
    }

    #[test]
    fn read_tree_lists_folders_and_configured_locations() {
        let dir = Dir::new("tree");
        let (_ws, p) = pack(&dir);
        assert!(read_tree(&p).unwrap().locations.is_empty());

        write(&p.join("APPDATA/b/c/x.txt"), "x");
        write(&p.join("APPDATA/b/Y.txt"), "yy");
        write(&p.join("APPDATA/a.txt"), "a");
        write(&p.join("APPDATA/Thumbs.db"), "junk");
        // A location set up in pack.json whose folder doesn't exist yet.
        set_location(&p, "Downloads", Some(LocationConfig::new(banada_core::manifest::LocationKind::Downloads))).unwrap();
        let tree = read_tree(&p).unwrap();
        let names: Vec<_> = tree.locations.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["APPDATA", "Downloads"]);
        let app = &tree.locations[0];
        assert_eq!((app.file_count(), app.dir_count()), (3, 2));
        assert_eq!(app.dirs[0].files[0], FileItem { name: "Y.txt".into(), size: 2, source: None });
        assert_eq!(tree.locations[1].file_count(), 0);
    }

    #[test]
    fn locations_can_be_added_renamed_and_deleted() {
        use banada_core::manifest::LocationKind;
        let dir = Dir::new("locations");
        let (_ws, p) = pack(&dir);
        let src = dir.0.join("src.txt");
        write(&src, "s");

        add_location(&p, "Tool", Some(LocationConfig::new(LocationKind::Ask))).unwrap();
        assert!(p.join("Tool").is_dir());
        add_paths(&p, "Tool", "", std::slice::from_ref(&src), &|_| {}).unwrap();
        assert!(is_invalid(add_location(&p, "a/b", None)));
        assert!(is_invalid(add_location(&p, "tool", None)), "differs only by capitals");

        // A folder with no settings keeps the kind its old name implied.
        add_location(&p, "Downloads", None).unwrap();
        rename_location(&p, "Downloads", "Stuff").unwrap();
        let c = read_pack_config(&p).unwrap();
        assert_eq!(c.location("Stuff").unwrap().kind, LocationKind::Downloads);

        rename_location(&p, "Tool", "MO2").unwrap();
        let c = read_pack_config(&p).unwrap();
        assert_eq!(c.location("MO2").unwrap().kind, LocationKind::Ask);
        assert!(c.location("Tool").is_none());
        assert!(c.sources.contains_key("MO2/src.txt"), "{:?}", c.sources);
        assert!(p.join("MO2/src.txt").is_file());
        assert!(is_invalid(rename_location(&p, "MO2", "Stuff")));

        delete_location(&p, "MO2").unwrap();
        let c = read_pack_config(&p).unwrap();
        assert!(!p.join("MO2").exists() && c.location("MO2").is_none() && c.sources.is_empty());
    }

    #[test]
    fn folder_edits_keep_sources_in_step() {
        let dir = Dir::new("folders");
        let (_ws, p) = pack(&dir);
        let outside = dir.0.join("x.ini");
        write(&outside, "[x]");

        add_folder(&p, "GAME", "", "Data").unwrap();
        add_folder(&p, "GAME", "Data", "SKSE").unwrap();
        assert!(p.join("GAME/Data/SKSE").is_dir());
        assert!(is_invalid(add_folder(&p, "GAME", "Data", "SKSE"))); // exists
        assert!(is_invalid(add_folder(&p, "GAME", "Nope", "x"))); // no parent
        for bad in ["a/b", "con", "bad.", "..", "", "a:b"] {
            assert!(is_invalid(add_folder(&p, "GAME", "", bad)), "{bad}");
        }

        add_paths(&p, "GAME", "Data/SKSE", std::slice::from_ref(&outside), &|_| {}).unwrap();
        let sources = || read_pack_config(&p).unwrap().sources;
        assert_eq!(sources()["GAME/Data/SKSE/x.ini"], outside.to_string_lossy());
        let tree = read_tree(&p).unwrap();
        assert_eq!(tree.locations[0].dirs[0].dirs[0].files[0].source.as_deref(), Some(&*outside.to_string_lossy()));

        assert!(is_invalid(rename_folder(&p, "GAME", "", "x")));
        rename_folder(&p, "GAME", "Data", "Data2").unwrap();
        assert!(p.join("GAME/Data2/SKSE/x.ini").is_file());
        assert_eq!(sources().keys().collect::<Vec<_>>(), ["GAME/Data2/SKSE/x.ini"]);

        remove_file(&p, "GAME", "Data2/SKSE/x.ini").unwrap();
        assert!(sources().is_empty());
        assert!(is_invalid(remove_file(&p, "GAME", "Data2/SKSE/x.ini")));

        add_paths(&p, "GAME", "Data2", std::slice::from_ref(&outside), &|_| {}).unwrap();
        delete_folder(&p, "GAME", "Data2/SKSE").unwrap();
        assert!(!p.join("GAME/Data2/SKSE").exists());
        assert_eq!(sources().len(), 1);
        delete_folder(&p, "GAME", "").unwrap();
        assert!(p.join("GAME").is_dir());
        assert_eq!(fs::read_dir(p.join("GAME")).unwrap().count(), 0);
        assert!(sources().is_empty());
        delete_folder(&p, "DOCUMENTS", "").unwrap(); // missing root: nothing to do
    }

    #[test]
    fn add_paths_copies_files_and_folders() {
        let dir = Dir::new("add");
        let (ws, p) = pack(&dir);
        let cfg = PackConfig {
            description: "keep me".into(),
            ..Default::default()
        };
        save_pack(&ws.mock(), "g", "p", &cfg).unwrap();

        let src = dir.0.join("src");
        write(&src.join("Mod/a.txt"), "a");
        write(&src.join("Mod/sub/deeper/b.txt"), "b");
        write(&src.join("Mod/Thumbs.db"), "junk");
        write(&src.join("readme.txt"), "v1");

        let seen = RefCell::new(Vec::new());
        let added = add_paths(
            &p,
            "DOCUMENTS",
            "",
            &[src.join("Mod"), src.join("readme.txt")],
            &|pr| seen.borrow_mut().push(pr),
        )
        .unwrap();
        assert_eq!(added, ["DOCUMENTS/Mod/a.txt", "DOCUMENTS/Mod/sub/deeper/b.txt", "DOCUMENTS/readme.txt"]);
        assert_eq!(fs::read_to_string(p.join("DOCUMENTS/Mod/sub/deeper/b.txt")).unwrap(), "b");
        assert!(!p.join("DOCUMENTS/Mod/Thumbs.db").exists());
        let seen = seen.into_inner();
        assert_eq!(seen.len(), 3);
        assert_eq!((seen[2].copied_files, seen[2].total_files), (3, 3));
        assert_eq!(seen[1].file, "DOCUMENTS/Mod/sub/deeper/b.txt");

        let config = read_pack_config(&p).unwrap();
        assert_eq!(config.description, "keep me");
        let original = src.join("Mod").join("sub").join("deeper").join("b.txt");
        assert_eq!(config.sources["DOCUMENTS/Mod/sub/deeper/b.txt"], original.to_string_lossy());

        // Adding again replaces the file and leaves no temp files behind.
        write(&src.join("readme.txt"), "version two");
        add_paths(&p, "DOCUMENTS", "Mod/sub", &[src.join("readme.txt")], &|_| {}).unwrap();
        add_paths(&p, "DOCUMENTS", "", &[src.join("readme.txt")], &|_| {}).unwrap();
        assert_eq!(fs::read_to_string(p.join("DOCUMENTS/readme.txt")).unwrap(), "version two");
        assert_eq!(read_tree(&p).unwrap().locations[0].file_count(), 4);
        assert!(!p.join("DOCUMENTS/readme.txt.part").exists());
    }

    #[test]
    fn a_source_inside_the_pack_is_refused() {
        let dir = Dir::new("self-add");
        let (ws, p) = pack(&dir);
        save_pack(&ws.mock(), "g", "p", &PackConfig::default()).unwrap();
        write(&p.join("GAME/Data/a.txt"), "original");
        write(&p.join("GAME/Data/Data/a.txt"), "deeper original");

        // Dropping GAME/Data onto itself would read files it has just overwritten.
        let err = add_paths(&p, "GAME", "Data", &[p.join("GAME/Data")], &|_| {}).unwrap_err();
        assert!(err.to_string().contains("already inside this pack"), "{err}");
        assert_eq!(fs::read_to_string(p.join("GAME/Data/Data/a.txt")).unwrap(), "deeper original");
        assert!(!p.join("GAME/Data/Data/Data").exists());
    }

    #[test]
    fn a_read_only_file_can_be_added_again() {
        let dir = Dir::new("readonly");
        let (ws, p) = pack(&dir);
        save_pack(&ws.mock(), "g", "p", &PackConfig::default()).unwrap();
        let src = dir.0.join("src/mod.ini");
        write(&src, "v1");
        let mut perms = fs::metadata(&src).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&src, perms).unwrap();

        add_paths(&p, "GAME", "", std::slice::from_ref(&src), &|_| {}).unwrap();
        // The copy must not keep the flag, or replacing it would fail with "access denied".
        add_paths(&p, "GAME", "", std::slice::from_ref(&src), &|_| {}).unwrap();
        assert!(!fs::metadata(p.join("GAME/mod.ini")).unwrap().permissions().readonly());

        // Let the temp folder be cleaned up.
        let mut perms = fs::metadata(&src).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        fs::set_permissions(&src, perms).unwrap();
    }

    #[test]
    fn an_existing_part_file_is_never_clobbered() {
        let dir = Dir::new("part");
        let (ws, p) = pack(&dir);
        save_pack(&ws.mock(), "g", "p", &PackConfig::default()).unwrap();
        write(&p.join("GAME/x.ini.part"), "someone's file");
        let src = dir.0.join("src/x.ini");
        write(&src, "new");

        let err = add_paths(&p, "GAME", "", std::slice::from_ref(&src), &|_| {}).unwrap_err();
        assert!(err.to_string().contains("in the way"), "{err}");
        assert_eq!(fs::read_to_string(p.join("GAME/x.ini.part")).unwrap(), "someone's file");
    }

    #[test]
    fn add_paths_rejects_bad_input_before_copying_anything() {
        let dir = Dir::new("reject");
        let (_ws, p) = pack(&dir);
        let good = dir.0.join("good.txt");
        write(&good, "ok");
        let none_copied = || !p.join("GAME").exists() || fs::read_dir(p.join("GAME")).unwrap().count() == 0;

        for parent in ["..", "../x", "/abs", "C:/x", "a\\b", "con"] {
            assert!(is_invalid(add_paths(&p, "GAME", parent, std::slice::from_ref(&good), &|_| {})), "{parent}");
        }
        // An absolute parent can't escape either: it's just a bad relative path.
        let abs = dir.0.to_string_lossy().into_owned();
        assert!(is_invalid(add_paths(&p, "GAME", &abs, std::slice::from_ref(&good), &|_| {})));
        assert!(is_invalid(add_paths(&p, "GAME", "", &[good.clone(), dir.0.join("missing.txt")], &|_| {})));

        // A folder with one bad name inside fails as a whole.
        let src = dir.0.join("Mod");
        write(&src.join("a.txt"), "a");
        write(&src.join("z/con.txt"), "reserved");
        let err = add_paths(&p, "GAME", "", &[good.clone(), src.clone()], &|_| {}).unwrap_err();
        assert!(err.to_string().contains("reserved"), "{err}");
        assert!(none_copied());

        // Two sources that would land on the same file.
        let other = dir.0.join("other");
        write(&other.join("GOOD.TXT"), "x");
        assert!(is_invalid(add_paths(&p, "GAME", "", &[good.clone(), other.join("GOOD.TXT")], &|_| {})));

        // A file where a folder is needed (GAME/Mod is a file, Mod/a.txt needs a folder).
        fs::remove_dir_all(src.join("z")).unwrap();
        write(&p.join("GAME/Mod"), "a file named Mod");
        assert!(is_invalid(add_paths(&p, "GAME", "", &[good.clone(), src.clone()], &|_| {})));
        assert!(!p.join("GAME/good.txt").exists());
    }

    #[cfg(windows)]
    #[test]
    fn links_are_refused_everywhere() {
        let dir = Dir::new("links");
        let (ws, p) = pack(&dir);
        let target = dir.0.join("target");
        write(&target.join("t.txt"), "t");

        // A junction inside a dropped folder: nothing is copied.
        let src = dir.0.join("src");
        write(&src.join("a.txt"), "a");
        junction(&src.join("link"), &target);
        let err = add_paths(&p, "GAME", "", std::slice::from_ref(&src), &|_| {}).unwrap_err();
        assert!(err.to_string().contains("link"), "{err}");
        assert!(!p.join("GAME/src").exists());
        // ...or dropped directly.
        assert!(is_invalid(add_paths(&p, "GAME", "", &[src.join("link")], &|_| {})));

        // A pack root folder that is a junction pointing elsewhere.
        junction(&p.join("APPDATA"), &target);
        assert!(is_invalid(read_tree(&p)));
        assert!(is_invalid(add_folder(&p, "APPDATA", "", "x")));
        assert!(is_invalid(add_paths(&p, "APPDATA", "", &[src.join("a.txt")], &|_| {})));
        assert!(is_invalid(delete_folder(&p, "APPDATA", "")));
        assert!(is_invalid(remove_file(&p, "APPDATA", "t.txt")));
        assert!(target.join("t.txt").is_file()); // untouched
        fs::remove_dir(p.join("APPDATA")).unwrap();

        // A junction deeper inside a root.
        fs::create_dir_all(p.join("GAME")).unwrap();
        junction(&p.join("GAME").join("deep"), &target);
        assert!(is_invalid(add_paths(&p, "GAME", "deep", &[src.join("a.txt")], &|_| {})));
        assert!(is_invalid(rename_folder(&p, "GAME", "deep", "x")));
        assert!(is_invalid(delete_folder(&p, "GAME", "deep")));
        assert!(!target.join("a.txt").exists());

        // Emptying the root removes the junction itself, never its target.
        delete_folder(&p, "GAME", "").unwrap();
        assert!(target.join("t.txt").is_file());

        // A pack folder that is a junction can't be deleted through it.
        junction(&ws.mock().join("g").join("linked"), &target);
        assert!(is_invalid(delete_pack(&ws.mock(), "g", "linked")));
        assert!(is_invalid(load_games(&ws.mock())));
        fs::remove_dir(ws.mock().join("g/linked")).unwrap();
        assert!(target.join("t.txt").is_file());
    }

    #[test]
    fn download_packs_move_into_their_own_folder_with_everything_in_them() {
        // Shaped like a real workspace: mod games, and a game holding two download packs.
        let dir = Dir::new("move-downloads");
        let m = dir.0.join("mock");
        write(&m.join("civ-6/game.json"), r#"{"name": "Civ 6"}"#);
        write(&m.join("civ-6/cream/pack.json"), r#"{"targets": [{"resolver": "steam", "app_id": "289070"}]}"#);
        write(&m.join("civ-6/cream/GAME/a.dll"), "dll");
        write(&m.join("dirt-town/game_and_crack/pack.json"), r#"{"locations": {"GAME": {"kind": "downloads"}}}"#);
        write(&m.join("dirt-town/game_and_crack/GAME/setup.exe"), "exe");
        write(&m.join("josh/game.json"), r#"{"name": "josh"}"#);
        let gay = r#"{"experience": "files", "locations": {"GAME": {"kind": "downloads"}}}"#;
        let really = r#"{"experience": "files", "locations": {"GAME": {"kind": "downloads", "folder": "test"}}}"#;
        write(&m.join("josh/gay/pack.json"), gay);
        write(&m.join("josh/gay/GAME/sub/big.bin"), "big");
        write(&m.join("josh/reallygay/pack.json"), really);
        write(&m.join("josh/reallygay/GAME/x.txt"), "x");

        let report = move_download_packs(&m).unwrap();
        assert_eq!(report.moved, ["gay", "reallygay"]);
        assert!(report.skipped.is_empty());
        // Moved whole, byte for byte; settings untouched.
        assert_eq!(fs::read_to_string(m.join("downloads/gay/pack.json")).unwrap(), gay);
        assert_eq!(fs::read_to_string(m.join("downloads/gay/GAME/sub/big.bin")).unwrap(), "big");
        assert_eq!(fs::read_to_string(m.join("downloads/reallygay/pack.json")).unwrap(), really);
        assert!(!m.join("josh/gay").exists());
        // Mod packs stay put, even one that installs into Downloads; the emptied game stays.
        assert!(m.join("dirt-town/game_and_crack/GAME/setup.exe").is_file());
        assert!(m.join("civ-6/cream/GAME/a.dll").is_file());
        assert!(m.join("josh/game.json").is_file());
        let games = load_games(&m).unwrap();
        let downloads = games.iter().find(|g| g.slug == DOWNLOADS_FOLDER).unwrap();
        assert_eq!(downloads.config.name, "Downloads");
        assert_eq!(downloads.packs.len(), 2);

        // Running it again changes nothing.
        assert_eq!(move_download_packs(&m).unwrap(), MoveReport::default());
    }

    #[test]
    fn a_download_pack_whose_name_is_taken_stays_where_it_is() {
        let dir = Dir::new("move-clash");
        let m = dir.0.join("mock");
        write(&m.join("downloads/Tools/DOWNLOADS/old.txt"), "old");
        write(&m.join("g/tools/pack.json"), r#"{"experience": "files"}"#);
        write(&m.join("g/tools/DOWNLOADS/new.txt"), "new");
        let report = move_download_packs(&m).unwrap();
        assert!(report.moved.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(m.join("g/tools/DOWNLOADS/new.txt").is_file());
        assert_eq!(fs::read_to_string(m.join("downloads/Tools/DOWNLOADS/old.txt")).unwrap(), "old");
    }

    #[test]
    fn settings_a_moved_pack_took_from_its_game_go_with_it() {
        let dir = Dir::new("move-inherit");
        let m = dir.0.join("mock");
        save_game(&m, "g", &game("G")).unwrap();
        write(&m.join("g/old/pack.json"), r#"{"experience": "files"}"#);
        write(&m.join("g/old/GAME/a.txt"), "a");
        write(&m.join("g/old/DOWNLOADS/b.txt"), "b");
        let before = load_games(&m).unwrap().into_iter().find(|g| g.slug == "g").unwrap();
        let game_config = before.config.clone();
        let old = before.packs[0].config.clone();
        let wanted = old.effective_location("GAME", &game_config);
        assert!(wanted.steam_app_id.is_some(), "the GAME folder takes the game's Steam id");

        let report = move_download_packs(&m).unwrap();
        assert_eq!(report.moved, ["old"]);
        let moved = load_games(&m).unwrap().into_iter().find(|g| g.slug == DOWNLOADS_FOLDER).unwrap();
        let config = &moved.packs[0].config;
        assert_eq!(config.effective_location("GAME", &moved.config), wanted);
        // Folders that took nothing from the game stay unlisted.
        assert!(config.location("DOWNLOADS").is_none());
    }
}

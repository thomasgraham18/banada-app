//! The mods' config files: finding them, matching each to its mod, and
//! saving changes safely.
//!
//! Configs live in three places in a server folder: `config/` (every
//! loader), `defaultconfigs/` (Forge and NeoForge: copied into each new
//! world) and `<world>/serverconfig/` (Forge and NeoForge: per world). Each
//! file is matched to a mod by its name, or by the name of the folder it is
//! in, against the mod ids and names read from the jars.
//!
//! Every save first copies the file as it was into
//! `banada-config-backups/<path>/<time>.<ext>` (the newest 20 are kept), and
//! refuses if the file changed on disk since it was opened. The first time a
//! file is seen, a copy is kept in `banada-config-backups/.first-seen/`, to
//! compare with later when the file itself says nothing about its defaults.
//! Nothing outside those folders and the config files themselves is written.

pub mod parse;

use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

pub use parse::{Format, Parsed, Setting, Value};

use crate::{mcserver::ModInfo, time, Error, Result};

/// Where saves keep the old copies, in the server folder.
pub const BACKUP_FOLDER: &str = "banada-config-backups";
/// The copies of files as first seen, inside [`BACKUP_FOLDER`].
const FIRST_SEEN: &str = ".first-seen";
/// Backups kept per file.
const KEEP_BACKUPS: usize = 20;
/// Bigger files are listed but not opened.
pub const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024;
/// Stop looking after this many files.
const MAX_FILES: usize = 4000;
/// How deep into a config folder to look.
const MAX_DEPTH: usize = 6;

/// Which of the three config folders a file is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// `config/`.
    Config,
    /// `defaultconfigs/`: copied into each new world.
    DefaultConfigs,
    /// `<world>/serverconfig/`: this world only.
    ServerConfig,
}

impl Place {
    pub fn label(self) -> &'static str {
        match self {
            Place::Config => "config",
            Place::DefaultConfigs => "default configs",
            Place::ServerConfig => "world config",
        }
    }
}

/// One config file.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigFile {
    /// Its path from the server folder, with `/` (`config/create-server.toml`).
    pub rel: String,
    pub place: Place,
    pub format: Format,
    pub size: u64,
    /// The file is gone (reset, or its mod removed) but has backups to restore.
    pub missing: bool,
}

impl ConfigFile {
    /// Its path inside its config folder (`create-server.toml`).
    pub fn name(&self) -> &str {
        let root_len = match self.place {
            Place::Config => "config/".len(),
            Place::DefaultConfigs => "defaultconfigs/".len(),
            Place::ServerConfig => self.rel.find("/serverconfig/").map_or(0, |i| i + "/serverconfig/".len()),
        };
        &self.rel[root_len.min(self.rel.len())..]
    }

    /// Too big to open in the panel.
    pub fn too_big(&self) -> bool {
        self.size > MAX_FILE_SIZE
    }
}

/// One mod's config files (or, with no mod, the files nothing matched).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigGroup {
    pub mod_id: Option<String>,
    /// The mod's name ("Other configs" for files no mod matched).
    pub name: String,
    pub files: Vec<ConfigFile>,
}

/// The name of the group of files no mod matched.
pub const OTHER: &str = "Other configs";

/// The config folders of this server: (path from the server folder, place).
pub fn roots(server: &Path) -> Vec<(String, Place)> {
    let mut roots = vec![("config".to_owned(), Place::Config), ("defaultconfigs".to_owned(), Place::DefaultConfigs)];
    roots.push((format!("{}/serverconfig", world_name(server)), Place::ServerConfig));
    roots
}

/// The world folder's name, from `server.properties` (`world` if it has none
/// or it names something outside the server folder).
pub fn world_name(server: &Path) -> String {
    let text = fs::read(server.join("server.properties")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let props = crate::mcserver::Properties::parse(&text);
    props
        .get("level-name")
        .map(str::trim)
        .filter(|n| !n.is_empty() && is_plain_name(n))
        .unwrap_or("world")
        .to_owned()
}

/// A single folder name: no slashes, no `..`, not absolute.
fn is_plain_name(name: &str) -> bool {
    let p = Path::new(name);
    p.components().count() == 1 && matches!(p.components().next(), Some(Component::Normal(_))) && !name.contains(['/', '\\', ':'])
}

/// Every config file in the server folder, grouped by mod (mods with no
/// config files are left out; unmatched files come last, as [`OTHER`]).
pub fn find(server: &Path, mods: &[ModInfo]) -> Result<Vec<ConfigGroup>> {
    let mut files = Vec::new();
    for (root, place) in roots(server) {
        let dir = server.join(&root);
        if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            walk(&dir, &root, place, 0, &mut files)?;
        }
        find_missing(server, &root, place, 0, &mut files);
    }
    let matcher = Matcher::new(mods);
    let mut groups: BTreeMap<(bool, String), ConfigGroup> = BTreeMap::new();
    for file in files {
        let first = file.name().split('/').next().unwrap_or("").to_owned();
        let m = matcher.find(&first);
        let (id, name) = match m {
            Some(m) => (m.id.clone(), m.name.clone()),
            None => (None, OTHER.to_owned()),
        };
        let key = (id.is_none(), name.to_lowercase());
        groups.entry(key).or_insert_with(|| ConfigGroup { mod_id: id, name, files: Vec::new() }).files.push(file);
    }
    let mut out: Vec<ConfigGroup> = groups.into_values().collect();
    for g in &mut out {
        g.files.sort_by_key(|f| (f.place != Place::Config, f.rel.to_lowercase()));
    }
    Ok(out)
}

fn walk(dir: &Path, rel: &str, place: Place, depth: usize, out: &mut Vec<ConfigFile>) -> Result<()> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir).map_err(|e| Error::io(dir, e))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() >= MAX_FILES {
            return Ok(());
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else { continue };
        let child_rel = format!("{rel}/{name}");
        if kind.is_dir() {
            walk(&entry.path(), &child_rel, place, depth + 1, out)?;
        } else if kind.is_file() {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".bak") || lower.ends_with(".old") || lower.contains(".banada-") {
                continue;
            }
            let Some(format) = Format::from_name(&name) else { continue };
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(ConfigFile { rel: child_rel, place, format, size, missing: false });
        }
    }
    Ok(())
}

/// Files that are gone but still have backups: each folder in the backup
/// folder that holds backups is named after its config file.
fn find_missing(server: &Path, rel: &str, place: Place, depth: usize, out: &mut Vec<ConfigFile>) {
    let Ok(entries) = fs::read_dir(backup_dir(server, rel)) else { return };
    for entry in entries.flatten() {
        if depth > MAX_DEPTH || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let child = format!("{rel}/{name}");
        if server.join(&child).is_file() {
            continue;
        }
        match Format::from_name(&name) {
            Some(format) if !backups(server, &child).is_empty() => {
                out.push(ConfigFile { rel: child, place, format, size: 0, missing: true });
            }
            _ => find_missing(server, &child, place, depth + 1, out),
        }
    }
}

/// Matches file and folder names to mods.
struct Matcher<'a> {
    /// (squashed id or name, the mod), longest first.
    names: Vec<(String, &'a ModInfo)>,
}

/// Lower case, letters and digits only ("Create-Server" → "createserver").
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl<'a> Matcher<'a> {
    fn new(mods: &'a [ModInfo]) -> Matcher<'a> {
        let mut names = Vec::new();
        for m in mods {
            if let Some(id) = &m.id {
                let id = squash(id);
                if id.len() >= 2 && !matches!(id.as_str(), "minecraft" | "java" | "forge" | "neoforge" | "fabricloader") {
                    names.push((id, m));
                }
            }
            let name = squash(&m.name);
            if name.len() >= 3 {
                names.push((name, m));
            }
        }
        // Longer names first, so "createaddition" wins over "create".
        names.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        Matcher { names }
    }

    /// The mod a file (`create-server.toml`) or folder (`create`) belongs to.
    fn find(&self, first: &str) -> Option<&'a ModInfo> {
        let stem = match first.rsplit_once('.') {
            Some((stem, ext)) if Format::from_name(&format!("x.{ext}")).is_some() => stem,
            _ => first,
        };
        // The name's words, dropping words from the end: "create-server" → "createserver", "create".
        let words: Vec<&str> = stem.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        for n in (1..=words.len()).rev() {
            let candidate = squash(&words[..n].concat());
            if let Some((_, m)) = self.names.iter().find(|(name, _)| *name == candidate) {
                return Some(m);
            }
        }
        // camelCase or run-together names ("createserver", "jeiClient"): a mod id it starts with.
        let whole = squash(stem);
        self.names.iter().find(|(name, _)| name.len() >= 4 && whole.starts_with(name.as_str())).map(|(_, m)| *m)
    }
}

/// The file at `rel`, checked: inside one of the config folders, no `..`,
/// and no link anywhere on the way (so a save can't land outside the server).
pub fn resolve(server: &Path, rel: &str) -> Result<PathBuf> {
    let bad = || Error::Invalid(format!("{rel} isn't a config file of this server"));
    let rel_path = Path::new(rel);
    if rel.contains('\\') || !rel_path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(bad());
    }
    let lower = rel.to_ascii_lowercase();
    let inside = roots(server).iter().any(|(root, _)| {
        let root = format!("{}/", root.to_ascii_lowercase());
        lower.starts_with(&root) && lower.len() > root.len()
    });
    if !inside {
        return Err(bad());
    }
    let mut path = server.to_path_buf();
    for part in rel.split('/') {
        path.push(part);
        if let Ok(meta) = fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                return Err(Error::Invalid(format!("{rel} goes through a link, so it isn't changed here")));
            }
        }
    }
    Ok(path)
}

/// A config file's text.
pub fn read(server: &Path, rel: &str) -> Result<String> {
    let path = resolve(server, rel)?;
    read_text(&path)
}

fn read_text(path: &Path) -> Result<String> {
    let meta = fs::metadata(path).map_err(|e| Error::io(path, e))?;
    if meta.len() > MAX_FILE_SIZE {
        return Err(Error::Invalid(format!("{} is too big to open here ({} KB)", path.display(), meta.len() / 1024)));
    }
    let bytes = fs::read(path).map_err(|e| Error::io(path, e))?;
    String::from_utf8(bytes).map_err(|_| Error::Invalid(format!("{} isn't plain text (UTF-8), so it can't be edited here", path.display())))
}

/// Save `new_text` into the config file at `rel`, if it still holds
/// `expected` (else someone changed it meanwhile). The old file is backed up
/// first. Formats that can be checked are checked, unless the old file
/// didn't pass the check either. Returns the backup's path.
pub fn save(server: &Path, rel: &str, format: Format, expected: &str, new_text: &str) -> Result<PathBuf> {
    let path = resolve(server, rel)?;
    if parse::validate(format, expected).is_ok() {
        parse::validate(format, new_text).map_err(|e| Error::Invalid(format!("Not saved: the new text has a mistake ({e})")))?;
    }
    let current = read_text(&path)?;
    if current != expected {
        return Err(Error::Invalid(format!("{rel} changed on disk since it was opened (perhaps the server rewrote it). Reload it and make the change again.")));
    }
    let backup = backup(server, rel, &current)?;
    crate::mcprocess::write_replacing(&path, new_text.as_bytes())?;
    Ok(backup)
}

/// The folder keeping `rel`'s backups.
fn backup_dir(server: &Path, rel: &str) -> PathBuf {
    let mut dir = server.join(BACKUP_FOLDER);
    for part in rel.split('/') {
        dir.push(part);
    }
    dir
}

/// Keep a copy of `text` as a backup of `rel` (the oldest past 20 are deleted).
pub fn backup(server: &Path, rel: &str, text: &str) -> Result<PathBuf> {
    let top = server.join(BACKUP_FOLDER);
    if fs::symlink_metadata(&top).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(Error::Invalid(format!("{} is a link, so no backups are written there", top.display())));
    }
    let dir = backup_dir(server, rel);
    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let ext = rel.rsplit_once('.').map(|(_, e)| e).unwrap_or("txt");
    let stamp = time::file_stamp_now();
    // Several in one second: number them on from the highest there.
    let highest = backups(server, rel).iter().map(|b| backup_order(&b.path)).filter(|(s, _)| *s == stamp).map(|(_, n)| n).max();
    let path = match highest {
        None => dir.join(format!("{stamp}.{ext}")),
        Some(n) => dir.join(format!("{stamp}-{}.{ext}", n + 1)),
    };
    fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
    let list = backups(server, rel);
    for old in list.iter().skip(KEEP_BACKUPS) {
        let _ = fs::remove_file(&old.path);
    }
    Ok(path)
}

/// One backup of a config file.
#[derive(Debug, Clone, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    /// "2026-12-20 05:56:12 UTC".
    pub when: String,
    pub size: u64,
}

/// `rel`'s backups, newest first.
pub fn backups(server: &Path, rel: &str) -> Vec<Backup> {
    let dir = backup_dir(server, rel);
    let Ok(entries) = fs::read_dir(&dir) else { return Vec::new() };
    let mut list: Vec<Backup> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stamp = name.split('.').next().unwrap_or("").to_owned();
            Backup { path: e.path(), when: stamp_words(&stamp), size: e.metadata().map(|m| m.len()).unwrap_or(0) }
        })
        .collect();
    list.sort_by_key(|b| std::cmp::Reverse(backup_order(&b.path)));
    list
}

/// Sorts backups by time, then by the number added within one second
/// ("…-12.toml", "…-12-2.toml", "…-12-10.toml").
fn backup_order(path: &Path) -> (String, u32) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = name.split('.').next().unwrap_or("");
    let (stamp, rest) = stem.split_at_checked(19).unwrap_or((stem, ""));
    (stamp.to_owned(), rest.trim_start_matches('-').parse().unwrap_or(1))
}

/// "2026-12-20_05-56-12" → "2026-12-20 05:56:12 UTC".
fn stamp_words(stamp: &str) -> String {
    let base = stamp.split('-').take(5).collect::<Vec<_>>();
    match stamp.split_once('_') {
        Some((date, clock)) if base.len() == 5 => {
            let clock: String = clock.splitn(4, '-').take(3).collect::<Vec<_>>().join(":");
            format!("{date} {clock} UTC")
        }
        _ => stamp.to_owned(),
    }
}

/// Put a backup back (the file as it is now is backed up first).
pub fn restore(server: &Path, rel: &str, backup_path: &Path) -> Result<()> {
    let path = resolve(server, rel)?;
    let dir = backup_dir(server, rel);
    if backup_path.parent() != Some(dir.as_path()) {
        return Err(Error::Invalid("That isn't one of this file's backups".into()));
    }
    let text = read_text(backup_path)?;
    if let Ok(current) = read_text(&path) {
        if current == text {
            return Ok(());
        }
        backup(server, rel, &current)?;
    }
    crate::mcprocess::write_replacing(&path, text.as_bytes())
}

/// Back the file up and delete it, so the mod writes a fresh one with its
/// defaults the next time the server starts.
pub fn reset_to_defaults(server: &Path, rel: &str) -> Result<PathBuf> {
    let path = resolve(server, rel)?;
    let current = read_text(&path)?;
    let saved = backup(server, rel, &current)?;
    fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    Ok(saved)
}

fn first_seen_path(server: &Path, rel: &str) -> PathBuf {
    let mut p = server.join(BACKUP_FOLDER).join(FIRST_SEEN);
    for part in rel.split('/') {
        p.push(part);
    }
    p
}

/// Keep a copy of the file as first seen, if there isn't one yet.
pub fn remember_first_seen(server: &Path, rel: &str, text: &str) {
    let p = first_seen_path(server, rel);
    if p.exists() {
        return;
    }
    if let Some(dir) = p.parent() {
        if fs::create_dir_all(dir).is_ok() {
            let _ = fs::write(&p, text);
        }
    }
}

/// Where a file's defaults come from, besides its own comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultsFrom {
    /// `defaultconfigs/<name>` (for a world's server config).
    DefaultConfigs,
    /// The copy kept the first time the panel saw it.
    FirstSeen,
}

impl DefaultsFrom {
    pub fn label(&self) -> &'static str {
        match self {
            DefaultsFrom::DefaultConfigs => "the copy in defaultconfigs",
            DefaultsFrom::FirstSeen => "the file as Banada first saw it",
        }
    }
}

/// The values a file is compared with: each setting's own `Default:`
/// comment when it has one, else the same key in the defaults file.
pub struct Defaults {
    pub from: Option<DefaultsFrom>,
    /// The whole defaults file, for formats without a form.
    pub text: Option<String>,
    values: BTreeMap<Vec<String>, Value>,
}

impl Defaults {
    /// The defaults for the file at `rel`, of `format`.
    pub fn load(server: &Path, file: &ConfigFile) -> Defaults {
        let mut found = None;
        if file.place == Place::ServerConfig {
            let other = format!("defaultconfigs/{}", file.name());
            if let Ok(text) = read(server, &other) {
                found = Some((DefaultsFrom::DefaultConfigs, text));
            }
        }
        if found.is_none() {
            if let Ok(text) = read_text(&first_seen_path(server, &file.rel)) {
                found = Some((DefaultsFrom::FirstSeen, text));
            }
        }
        let (from, text, values) = match found {
            Some((from, text)) => {
                let values = parse::parse(file.format, &text)
                    .map(|p| p.settings.into_iter().map(|s| (s.path, s.value)).collect())
                    .unwrap_or_default();
                (Some(from), Some(text), values)
            }
            None => (None, None, BTreeMap::new()),
        };
        Defaults { from, text, values }
    }

    /// A setting's default, and whether it came from the file's own comment.
    pub fn of(&self, s: &Setting) -> Option<(Value, bool)> {
        s.default.clone().map(|v| (v, true)).or_else(|| self.values.get(&s.path).and_then(|v| v.fitted(&s.value)).map(|v| (v, false)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcserver::ModKind;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-modconfig-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn m(id: &str, name: &str) -> ModInfo {
        ModInfo {
            file: format!("{id}.jar"),
            enabled: true,
            size: 1,
            id: Some(id.to_owned()),
            name: name.to_owned(),
            version: None,
            kinds: vec![ModKind::NeoForge],
            environment: None,
        }
    }

    #[test]
    fn finds_and_matches_configs() {
        let dir = temp("find");
        write(&dir, "server.properties", "level-name=myworld\n");
        write(&dir, "config/create-server.toml", "a = 1\n");
        write(&dir, "config/createaddition-common.toml", "a = 1\n");
        write(&dir, "config/jei/jei-client.ini", "a=1\n");
        write(&dir, "config/sodium-options.json", "{}");
        write(&dir, "config/mystery.toml", "a = 1\n");
        write(&dir, "config/notes.png", "png");
        write(&dir, "config/old.toml.bak", "a = 1\n");
        write(&dir, "defaultconfigs/create-server.toml", "a = 1\n");
        write(&dir, "myworld/serverconfig/create-server.toml", "a = 1\n");
        write(&dir, "world/serverconfig/ignored.toml", "a = 1\n");
        let mods = vec![m("create", "Create"), m("createaddition", "Create Crafts & Additions"), m("jei", "Just Enough Items"), m("sodium", "Sodium")];
        let groups = find(&dir, &mods).unwrap();
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Create", "Create Crafts & Additions", "Just Enough Items", "Sodium", OTHER]);
        let create: Vec<&str> = groups[0].files.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(create, ["config/create-server.toml", "defaultconfigs/create-server.toml", "myworld/serverconfig/create-server.toml"]);
        assert_eq!(groups[0].files[2].place, Place::ServerConfig);
        assert_eq!(groups[0].files[2].name(), "create-server.toml");
        assert_eq!(groups[2].files[0].name(), "jei/jei-client.ini");
        assert_eq!(groups[4].files.len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn resolve_refuses_paths_outside_config_folders() {
        let dir = temp("resolve");
        write(&dir, "config/a.toml", "a = 1\n");
        assert!(resolve(&dir, "config/a.toml").is_ok());
        assert!(resolve(&dir, "config/../server.properties").is_err());
        assert!(resolve(&dir, "server.properties").is_err());
        assert!(resolve(&dir, "/config/a.toml").is_err());
        assert!(resolve(&dir, "config\\a.toml").is_err());
        assert!(resolve(&dir, "config").is_err());
        assert!(resolve(&dir, "mods/x.jar").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_backs_up_and_refuses_stale_or_broken_text() {
        let dir = temp("save");
        write(&dir, "config/a.toml", "# hi\nx = 1\n");
        let old = read(&dir, "config/a.toml").unwrap();
        // A mistake isn't saved.
        assert!(save(&dir, "config/a.toml", Format::Toml, &old, "x = = 2\n").is_err());
        let backup = save(&dir, "config/a.toml", Format::Toml, &old, "# hi\nx = 2\n").unwrap();
        assert_eq!(fs::read_to_string(&backup).unwrap(), old);
        assert_eq!(read(&dir, "config/a.toml").unwrap(), "# hi\nx = 2\n");
        // Saving over a file that changed meanwhile is refused.
        assert!(save(&dir, "config/a.toml", Format::Toml, &old, "x = 3\n").is_err());
        let list = backups(&dir, "config/a.toml");
        assert_eq!(list.len(), 1);
        assert!(list[0].when.ends_with("UTC"));
        // Restore puts it back, and backs up the current one first.
        restore(&dir, "config/a.toml", &list[0].path).unwrap();
        assert_eq!(read(&dir, "config/a.toml").unwrap(), old);
        assert_eq!(backups(&dir, "config/a.toml").len(), 2);
        assert!(restore(&dir, "config/a.toml", &dir.join("config/a.toml")).is_err());
        // Reset deletes it after a backup.
        reset_to_defaults(&dir, "config/a.toml").unwrap();
        assert!(!dir.join("config/a.toml").exists());
        assert_eq!(backups(&dir, "config/a.toml").len(), 3);
        // It is still listed, so its backups can be reached.
        let groups = find(&dir, &[]).unwrap();
        assert!(groups[0].files[0].missing);
        restore(&dir, "config/a.toml", &backups(&dir, "config/a.toml")[0].path).unwrap();
        assert!(!find(&dir, &[]).unwrap()[0].files[0].missing);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keeps_twenty_backups() {
        let dir = temp("prune");
        write(&dir, "config/a.json", "{}");
        for i in 0..25 {
            backup(&dir, "config/a.json", &format!("{{\"n\": {i}}}")).unwrap();
        }
        let list = backups(&dir, "config/a.json");
        assert_eq!(list.len(), KEEP_BACKUPS);
        // The newest is first, and never the one deleted.
        assert_eq!(fs::read_to_string(&list[0].path).unwrap(), "{\"n\": 24}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn defaults_from_comments_defaultconfigs_and_first_seen() {
        let dir = temp("defaults");
        write(&dir, "defaultconfigs/m-server.toml", "a = 1\nb = 2\n");
        write(&dir, "world/serverconfig/m-server.toml", "#Default: 5\na = 7\nb = 3\n");
        let file = ConfigFile { rel: "world/serverconfig/m-server.toml".into(), place: Place::ServerConfig, format: Format::Toml, size: 1, missing: false };
        let d = Defaults::load(&dir, &file);
        assert_eq!(d.from, Some(DefaultsFrom::DefaultConfigs));
        let p = parse::parse(Format::Toml, &read(&dir, &file.rel).unwrap()).unwrap();
        assert_eq!(d.of(&p.settings[0]), Some((Value::Int(5), true)));
        assert_eq!(d.of(&p.settings[1]), Some((Value::Int(2), false)));

        write(&dir, "config/n.json", "{\"x\": true}");
        let text = read(&dir, "config/n.json").unwrap();
        remember_first_seen(&dir, "config/n.json", &text);
        remember_first_seen(&dir, "config/n.json", "{\"x\": false}");
        let file = ConfigFile { rel: "config/n.json".into(), place: Place::Config, format: Format::Json, size: 1, missing: false };
        let d = Defaults::load(&dir, &file);
        assert_eq!(d.from, Some(DefaultsFrom::FirstSeen));
        let p = parse::parse(Format::Json, "{\"x\": false}").unwrap();
        assert_eq!(d.of(&p.settings[0]), Some((Value::Bool(true), false)));
        fs::remove_dir_all(&dir).unwrap();
    }
}

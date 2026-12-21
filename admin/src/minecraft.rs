//! Minecraft packs: importing the owner's Prism instance export.
//!
//! The owner exports his instance from Prism ("Export Instance" → zip). The
//! import unpacks it into `mock/minecraft/<pack>/INSTANCE/`, leaving out
//! everything on the never-ship list (worlds, Distant Horizons data,
//! screenshots, logs, crash reports: see `banada_core::minecraft`), and
//! takes this PC's own details out of `instance.cfg` (the Java path, play
//! time, the link to a Modrinth/CurseForge pack). Everything else ships,
//! `options.txt` (keybinds, video settings) and configs included.
//!
//! The new files are unpacked into a staging folder first and swapped in
//! with renames, so a failed import leaves the pack as it was. Publishing
//! then works like any pack: only changed files are uploaded, and a changed
//! instance gets the next version number.

use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use banada_core::{
    detect::prism::cfg_value,
    manifest::{is_safe_id, RelPath},
    minecraft::{self, MinecraftInfo, INSTANCE_CFG, INSTANCE_LOCATION, PACK_FILE},
};

use crate::{
    error::{AdminError, Result},
    publish::{to_json, write_atomic},
    scan::{is_junk, is_link, read_pack_config, Experience, GameConfig, PackConfig},
    workspace::Workspace,
};

/// The folder in `mock/` that holds every Minecraft pack.
pub const MINECRAFT_FOLDER: &str = "minecraft";

/// Settings in `instance.cfg` that only make sense on the PC the export was
/// made on, or that would make Prism treat the instance as someone else's
/// modpack. Left out on import, so a friend's Prism uses its own.
const MACHINE_KEYS: &[&str] = &[
    "JavaPath",
    "JavaVersion",
    "JavaArchitecture",
    "JavaRealArchitecture",
    "JavaVendor",
    "JavaSignature",
    "OverrideJavaLocation",
    "OverrideJava",
    "AutomaticJava",
    "lastLaunchTime",
    "lastTimePlayed",
    "totalTimePlayed",
    "linkedInstances",
    "ManagedPack",
    "ManagedPackID",
    "ManagedPackName",
    "ManagedPackType",
    "ManagedPackVersionID",
    "ManagedPackVersionName",
];

/// Memory settings in `instance.cfg`. They are sized for the owner's PC, and a
/// friend with less RAM might not be able to start the pack with them, so they
/// are left out on import too: without them Prism uses the friend's own default.
pub const MEMORY_KEYS: &[&str] = &["OverrideMemory", "MinMemAlloc", "MaxMemAlloc", "PermGen"];

/// The first memory setting (`MEMORY_KEYS`) in an `instance.cfg` text, if any.
pub fn memory_key_in(instance_cfg: &str) -> Option<&'static str> {
    instance_cfg.lines().find_map(|line| {
        let key = line.split_once('=')?.0.trim();
        MEMORY_KEYS.iter().copied().find(|k| k.eq_ignore_ascii_case(key))
    })
}

/// What an export holds, before anything is unpacked.
#[derive(Debug, Clone)]
pub struct ExportPreview {
    /// From mmc-pack.json, or why it can't be read.
    pub info: std::result::Result<MinecraftInfo, String>,
    /// The instance's name in Prism (`name=` in instance.cfg).
    pub instance_name: Option<String>,
    /// What will ship: path in the instance → size.
    pub ships: BTreeMap<String, u64>,
    /// Never shipped: the player's own things found in the export.
    pub never: Vec<String>,
    /// Left out for another reason, with the reason (outside the instance, a link, ...).
    pub ignored: Vec<(String, String)>,
}

impl ExportPreview {
    pub fn total_bytes(&self) -> u64 {
        self.ships.values().fold(0u64, |a, b| a.saturating_add(*b))
    }

    /// Paths grouped by their first two parts (".minecraft/mods"), with a
    /// file count each, for a short summary.
    pub fn groups<'a>(paths: impl Iterator<Item = &'a String>) -> Vec<(String, usize)> {
        let mut groups: BTreeMap<String, usize> = BTreeMap::new();
        for p in paths {
            let parts: Vec<&str> = p.split('/').collect();
            let key = if parts.len() > 2 || (parts.len() == 2 && parts[0].starts_with('.')) {
                format!("{}/", parts[..2.min(parts.len() - 1)].join("/"))
            } else if parts.len() == 2 {
                format!("{}/", parts[0])
            } else {
                p.clone()
            };
            *groups.entry(key).or_default() += 1;
        }
        groups.into_iter().collect()
    }

    /// Can this export be imported at all?
    pub fn check(&self) -> Result<()> {
        if let Err(why) = &self.info {
            return Err(AdminError::Invalid(format!("This isn't a Prism instance export ({why}).")));
        }
        if !self.ships.keys().any(|p| p.eq_ignore_ascii_case(INSTANCE_CFG)) {
            return Err(AdminError::Invalid("This export has no instance.cfg, so it isn't a Prism instance export.".into()));
        }
        Ok(())
    }
}

fn zip_error(zip: &Path, e: impl std::fmt::Display) -> AdminError {
    AdminError::Invalid(format!("`{}` can't be read as a zip: {e}", zip.display()))
}

/// One usable entry of the zip: its index and its path in the instance.
struct Entry {
    index: usize,
    path: RelPath,
    size: u64,
}

/// Read the zip's table of contents and sort every entry into "ships",
/// "never ships" and "ignored". Nothing is unpacked.
fn read_entries(zip_path: &Path) -> Result<(zip::ZipArchive<File>, ExportPreview, Vec<Entry>)> {
    let file = File::open(zip_path).map_err(|e| AdminError::io(zip_path, e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| zip_error(zip_path, e))?;

    // Every name first, to find the instance's root: the folder that holds
    // mmc-pack.json (the zip's top level, or one folder down).
    let mut names = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| zip_error(zip_path, e))?;
        let name = entry.name().map_err(|e| zip_error(zip_path, e))?.replace('\\', "/");
        names.push((i, name, entry.is_dir(), entry.is_symlink(), entry.size()));
    }
    let root = names
        .iter()
        .filter(|(_, n, dir, ..)| !dir && (n == PACK_FILE || n.ends_with(&format!("/{PACK_FILE}"))))
        .map(|(_, n, ..)| n[..n.len() - PACK_FILE.len()].to_owned())
        .min_by_key(|prefix| prefix.matches('/').count());

    let mut preview = ExportPreview {
        info: Err(format!("it has no {PACK_FILE}")),
        instance_name: None,
        ships: BTreeMap::new(),
        never: Vec::new(),
        ignored: Vec::new(),
    };
    let Some(root) = root else {
        return Ok((archive, preview, Vec::new()));
    };
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for (index, name, dir, link, size) in names {
        if dir {
            continue;
        }
        let Some(rel) = name.strip_prefix(&root) else {
            preview.ignored.push((name, "outside the instance".into()));
            continue;
        };
        if link {
            preview.ignored.push((rel.to_owned(), "a link".into()));
            continue;
        }
        let file_name = rel.rsplit('/').next().unwrap_or(rel);
        if is_junk(file_name) {
            continue;
        }
        let path = match RelPath::new(rel) {
            Ok(p) => p,
            Err(why) => {
                preview.ignored.push((rel.to_owned(), why));
                continue;
            }
        };
        if minecraft::never_shipped(path.as_str()) {
            preview.never.push(path.as_str().to_owned());
            continue;
        }
        if !seen.insert(path.as_str().to_lowercase()) {
            preview.ignored.push((rel.to_owned(), "listed twice (names ignore capitals on Windows)".into()));
            continue;
        }
        preview.ships.insert(path.as_str().to_owned(), size);
        entries.push(Entry { index, path, size });
    }

    // The two small files that describe the instance.
    let mut read_small = |wanted: &str| -> Option<Vec<u8>> {
        let entry = entries.iter().find(|e| e.path.as_str().eq_ignore_ascii_case(wanted))?;
        let mut f = archive.by_index(entry.index).ok()?;
        let mut bytes = Vec::new();
        f.by_ref().take(1024 * 1024).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    preview.info = match read_small(PACK_FILE) {
        Some(bytes) => minecraft::read_pack_file(&bytes),
        None => Err(format!("its {PACK_FILE} can't be read")),
    };
    preview.instance_name = read_small(INSTANCE_CFG)
        .and_then(|b| cfg_value(&String::from_utf8_lossy(&b), "name"))
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty());
    Ok((archive, preview, entries))
}

/// What a Prism export holds, without unpacking it.
pub fn preview_export(zip_path: &Path) -> Result<ExportPreview> {
    read_entries(zip_path).map(|(_, preview, _)| preview)
}

/// What an import did.
#[derive(Debug, Clone)]
pub struct ImportReport {
    pub pack_id: String,
    pub files: usize,
    pub bytes: u64,
    /// Files left out because they never ship.
    pub left_out: usize,
    pub info: MinecraftInfo,
    /// The pack existed before (its files were replaced).
    pub replaced: bool,
}

/// Import a Prism export into `mock/minecraft/<pack_id>`: a new pack named
/// `name`, or (if it exists) the same pack with a newer instance. The
/// pack's name, description and server are kept when replacing; `name`
/// only fills in a new pack's name.
pub fn import_export(ws: &Workspace, zip_path: &Path, pack_id: &str, name: &str) -> Result<ImportReport> {
    if !is_safe_id(pack_id) {
        return Err(AdminError::Invalid(format!(
            "pack id `{pack_id}`: ids may only use letters, digits, `-` and `_` (up to 64 characters)"
        )));
    }
    let (mut archive, preview, entries) = read_entries(zip_path)?;
    preview.check()?;
    let info = preview.info.clone().map_err(AdminError::Invalid)?;

    let mock = ws.mock();
    let game_dir = mock.join(MINECRAFT_FOLDER);
    let pack_dir = game_dir.join(pack_id);
    let existing = real_dir(&pack_dir)?;
    let config = if existing {
        let config = read_pack_config(&pack_dir)?;
        if config.experience != Experience::Minecraft {
            return Err(AdminError::Invalid(format!("`{pack_id}` is already a pack that isn't a Minecraft pack")));
        }
        config
    } else {
        // Ids are unique across every folder (they name friends' install records).
        if let Some(other) = id_in_use(&mock, pack_id)? {
            return Err(AdminError::Invalid(format!("the id `{pack_id}` is already used by a pack in `{other}`")));
        }
        PackConfig {
            name: Some(name.trim().to_owned()).filter(|n| !n.is_empty()),
            experience: Experience::Minecraft,
            ..Default::default()
        }
    };
    let display_name = config.name.clone().unwrap_or_else(|| pack_id.to_owned());

    // 1. Unpack into a staging folder next to mock/ (same disk, so the swap is a rename).
    let staging_root = ws.root.join("import-staging");
    let staging = staging_root.join(pack_id);
    if real_dir(&staging)? {
        fs::remove_dir_all(&staging).map_err(|e| AdminError::io(&staging, e))?;
    }
    let instance_new = staging.join(INSTANCE_LOCATION);
    fs::create_dir_all(&instance_new).map_err(|e| AdminError::io(&instance_new, e))?;
    let unpacked = (|| -> Result<u64> {
        let mut bytes = 0u64;
        for entry in &entries {
            let dest = entry.path.components().fold(instance_new.clone(), |p, c| p.join(c));
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| AdminError::io(parent, e))?;
            }
            let mut from = archive.by_index(entry.index).map_err(|e| zip_error(zip_path, e))?;
            if entry.path.as_str().eq_ignore_ascii_case(INSTANCE_CFG) {
                let mut text = Vec::new();
                from.by_ref().take(4 * 1024 * 1024).read_to_end(&mut text).map_err(|e| zip_error(zip_path, e))?;
                let cleaned = clean_instance_cfg(&String::from_utf8_lossy(&text), &display_name);
                fs::write(&dest, cleaned.as_bytes()).map_err(|e| AdminError::io(&dest, e))?;
                bytes += cleaned.len() as u64;
                continue;
            }
            let mut to = File::create(&dest).map_err(|e| AdminError::io(&dest, e))?;
            // Never more than the zip said (a damaged entry can't fill the disk).
            let copied = std::io::copy(&mut from.by_ref().take(entry.size), &mut to)
                .map_err(|e| zip_error(zip_path, e))?;
            to.flush().map_err(|e| AdminError::io(&dest, e))?;
            if copied != entry.size {
                return Err(zip_error(zip_path, format!("{} is shorter than it should be", entry.path.as_str())));
            }
            bytes += copied;
        }
        Ok(bytes)
    })();
    let bytes = match unpacked {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(e);
        }
    };

    put_in_place(ws, &pack_dir, &staging, &instance_new, config)?;

    Ok(ImportReport {
        pack_id: pack_id.to_owned(),
        files: entries.len(),
        bytes,
        left_out: preview.never.len(),
        info,
        replaced: existing,
    })
}

/// Swap a staged instance into a pack: the old instance aside, the new one
/// in, the old one away; then `pack.json`. `staging` (which holds
/// `instance_new`) is removed. If the swap fails the pack is as it was.
pub(crate) fn put_in_place(ws: &Workspace, pack_dir: &Path, staging: &Path, instance_new: &Path, mut config: PackConfig) -> Result<()> {
    let game_dir = ws.mock().join(MINECRAFT_FOLDER);
    if !real_dir(&game_dir)? {
        fs::create_dir_all(&game_dir).map_err(|e| AdminError::io(&game_dir, e))?;
    }
    let game_json = game_dir.join("game.json");
    if fs::symlink_metadata(&game_json).is_err() {
        write_atomic(&game_json, &to_json(&GameConfig { name: "Minecraft".into(), ..Default::default() }))?;
    }
    fs::create_dir_all(pack_dir).map_err(|e| AdminError::io(pack_dir, e))?;
    let instance = pack_dir.join(INSTANCE_LOCATION);
    let old = staging.join("previous");
    let had_old = real_dir(&instance)?;
    if had_old {
        fs::rename(&instance, &old).map_err(|e| AdminError::io(&instance, e))?;
    }
    if let Err(e) = fs::rename(instance_new, &instance) {
        if had_old {
            let _ = fs::rename(&old, &instance);
        }
        let _ = fs::remove_dir_all(staging);
        return Err(AdminError::io(&instance, e));
    }
    let _ = fs::remove_dir_all(staging);
    if let Some(root) = staging.parent() {
        let _ = fs::remove_dir(root); // only if empty
    }

    // pack.json: a Minecraft pack, everything kept.
    config.experience = Experience::Minecraft;
    write_atomic(&pack_dir.join("pack.json"), &to_json(&config))
}

/// Rename the instance in Prism to the pack's display name (after the
/// owner renames the pack). Does nothing if the pack has no instance.cfg.
pub fn set_instance_name(pack_dir: &Path, name: &str) -> Result<()> {
    let cfg = pack_dir.join(INSTANCE_LOCATION).join(INSTANCE_CFG);
    match fs::symlink_metadata(&cfg) {
        Ok(md) if is_link(&md) => return Err(crate::scan::link_error(&cfg)),
        Ok(_) => {}
        Err(_) => return Ok(()),
    }
    let text = fs::read_to_string(&cfg).map_err(|e| AdminError::io(&cfg, e))?;
    let cleaned = clean_instance_cfg(&text, name);
    if cleaned != text {
        write_atomic(&cfg, cleaned.as_bytes())?;
    }
    Ok(())
}

/// `instance.cfg` without this PC's own settings (`MACHINE_KEYS`, `MEMORY_KEYS`), what was
/// filled in on Prism's export windows (`Export...`: see `pack_details`) or anything
/// that would run commands on a friend's PC (`minecraft::RUNS_COMMANDS`), and with
/// `name` as the instance's name. Other lines stay exactly as they were.
pub fn clean_instance_cfg(text: &str, name: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut named = false;
    for line in text.lines() {
        let key = line.split_once('=').map(|(k, _)| k.trim());
        match key {
            Some(k) if MACHINE_KEYS.iter().chain(MEMORY_KEYS).chain(minecraft::RUNS_COMMANDS).any(|m| m.eq_ignore_ascii_case(k)) => continue,
            Some(k) if k.starts_with("Export") => continue,
            Some("name") => {
                if !named {
                    out.push(format!("name={}", cfg_quote(name)));
                    named = true;
                }
            }
            _ => out.push(line.to_owned()),
        }
    }
    if !named {
        // After the [General] header if there is one, else at the top.
        let at = out.iter().position(|l| l.trim() == "[General]").map_or(0, |i| i + 1);
        out.insert(at, format!("name={}", cfg_quote(name)));
    }
    let mut s = out.join(newline);
    s.push_str(newline);
    s
}

/// A value written the way Qt's INI format reads it back.
pub(crate) fn cfg_quote(value: &str) -> String {
    let value: String = value.chars().filter(|c| !c.is_control()).collect();
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    if escaped.contains([';', '=', ',', '"', '#']) || escaped != escaped.trim() {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// Is `path` a real folder? (`false` when nothing is there; a link or a
/// file is an error.)
pub(crate) fn real_dir(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(md) if is_link(&md) => Err(crate::scan::link_error(path)),
        Ok(md) if md.is_dir() => Ok(true),
        Ok(_) => Err(AdminError::Invalid(format!("`{}` is a file, not a folder", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(AdminError::io(path, e)),
    }
}

/// The folder (game) that already has a pack with this id, if any.
fn id_in_use(mock: &Path, pack_id: &str) -> Result<Option<String>> {
    let Ok(games) = fs::read_dir(mock) else { return Ok(None) };
    for game in games.flatten() {
        let Ok(packs) = fs::read_dir(game.path()) else { continue };
        for pack in packs.flatten() {
            let is_dir = pack.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && pack.file_name().to_string_lossy().eq_ignore_ascii_case(pack_id) {
                return Ok(Some(game.file_name().to_string_lossy().into_owned()));
            }
        }
    }
    Ok(None)
}

/// The pack folder for a Minecraft pack id.
pub fn pack_dir(ws: &Workspace, pack_id: &str) -> PathBuf {
    ws.mock().join(MINECRAFT_FOLDER).join(pack_id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{plan, publish, Bump, HashCache, PublishOptions};

    /// Write a zip with these (name, content) entries.
    pub(crate) fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in entries {
            if name.ends_with('/') {
                w.add_directory(name.trim_end_matches('/'), opts).unwrap();
            } else {
                w.start_file(*name, opts).unwrap();
                w.write_all(body).unwrap();
            }
        }
        w.finish().unwrap();
    }

    const PACK_JSON: &[u8] = br#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.21.1"},
        {"uid":"net.fabricmc.fabric-loader","version":"0.16.5"}]}"#;
    const CFG: &[u8] = b"[General]\r\nInstanceType=OneSix\r\nJavaPath=C:/Users/you/java/bin/javaw.exe\r\n\
        OverrideJavaLocation=true\r\nMaxMemAlloc=6144\r\nname=Thomas's pack\r\ntotalTimePlayed=99999\r\n";

    pub(crate) fn export(path: &Path, options: &str) {
        make_zip(
            path,
            &[
                ("instance.cfg", CFG),
                ("mmc-pack.json", PACK_JSON),
                (".minecraft/", b""),
                (".minecraft/options.txt", options.as_bytes()),
                (".minecraft/mods/sodium.jar", b"jar bytes"),
                (".minecraft/config/sodium.json", b"{}"),
                (".minecraft/saves/World/level.dat", b"world"),
                (".minecraft/screenshots/a.png", b"png"),
                (".minecraft/logs/latest.log", b"log"),
                (".minecraft/crash-reports/c.txt", b"crash"),
                (".minecraft/Distant_Horizons_server_data/srv/DistantHorizons.sqlite", b"lod"),
                (".minecraft/Thumbs.db", b"junk"),
            ],
        );
    }

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-admin-test-mc-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn preview_sorts_what_ships_from_what_never_does() {
        let t = Tmp::new("preview");
        let zip = t.0.join("export.zip");
        export(&zip, "key_key.forward:key.keyboard.w\n");
        let p = preview_export(&zip).unwrap();
        p.check().unwrap();
        assert_eq!(p.info.as_ref().unwrap().summary(), "Minecraft 1.21.1 · Fabric 0.16.5");
        assert_eq!(p.instance_name.as_deref(), Some("Thomas's pack"));
        let ships: Vec<&str> = p.ships.keys().map(String::as_str).collect();
        assert_eq!(
            ships,
            [".minecraft/config/sodium.json", ".minecraft/mods/sodium.jar", ".minecraft/options.txt", "instance.cfg", "mmc-pack.json"]
        );
        assert_eq!(p.never.len(), 5, "{:?}", p.never);
        let groups = ExportPreview::groups(p.never.iter());
        assert!(groups.contains(&(".minecraft/saves/".to_owned(), 1)), "{groups:?}");

        // An export inside one folder works the same.
        let nested = t.0.join("nested.zip");
        make_zip(&nested, &[("My Pack/instance.cfg", CFG), ("My Pack/mmc-pack.json", PACK_JSON), ("readme.txt", b"x")]);
        let p = preview_export(&nested).unwrap();
        assert_eq!(p.ships.len(), 2);
        assert_eq!(p.ignored, [("readme.txt".to_owned(), "outside the instance".to_owned())]);

        // Not an export at all.
        let other = t.0.join("other.zip");
        make_zip(&other, &[("a.txt", b"x")]);
        assert!(preview_export(&other).unwrap().check().is_err());
        fs::write(t.0.join("bad.zip"), b"not a zip").unwrap();
        assert!(preview_export(&t.0.join("bad.zip")).is_err());
    }

    /// The example export in example-mock (made like Prism's, with a
    /// `minecraft` folder) previews as expected.
    #[test]
    fn the_example_export_previews() {
        let zip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../example-mock/Example Pack (Prism export).zip");
        let p = preview_export(&zip).unwrap();
        p.check().unwrap();
        assert_eq!(p.info.as_ref().unwrap().summary(), "Minecraft 1.21.1 · Fabric 0.16.5");
        assert_eq!(p.instance_name.as_deref(), Some("Example Pack"));
        let ships: Vec<&str> = p.ships.keys().map(String::as_str).collect();
        assert_eq!(
            ships,
            [
                "instance.cfg",
                "minecraft/config/example-mod.toml",
                "minecraft/mods/example-mod-1.0.jar",
                "minecraft/options.txt",
                "minecraft/servers.dat",
                "mmc-pack.json"
            ]
        );
        assert_eq!(p.never.len(), 6, "{:?}", p.never);
        assert!(p.ignored.is_empty(), "{:?}", p.ignored);
    }

    #[test]
    fn commands_in_instance_cfg_never_ship() {
        let cfg = "[General]\nWrapperCommand=C:/tools/wrap.exe\njvmargs=-javaagent:x.jar\nname=P\n";
        assert_eq!(minecraft::command_key_in(cfg), Some("WrapperCommand"));
        let cleaned = clean_instance_cfg(cfg, "P");
        assert_eq!(minecraft::command_key_in(&cleaned), None, "{cleaned}");

        // A pack whose instance.cfg has one anyway (edited by hand) doesn't publish.
        let t = Tmp::new("commands");
        let ws = Workspace::new(t.0.join("ws"));
        ws.init().unwrap();
        let zip = t.0.join("export.zip");
        export(&zip, "");
        import_export(&ws, &zip, "p", "P").unwrap();
        let cfg_path = pack_dir(&ws, "p").join(INSTANCE_LOCATION).join(INSTANCE_CFG);
        let mut text = fs::read_to_string(&cfg_path).unwrap();
        text.push_str("PreLaunchCommand=calc.exe\r\n");
        fs::write(&cfg_path, text).unwrap();
        let opts = PublishOptions {
            notes: None,
            mock: ws.mock(),
            site: ws.site(),
            base_url: "http://localhost".into(),
            bump: Bump::Patch,
            only: None,
        };
        let err = publish(&opts, &|_| {}).unwrap_err().to_string();
        assert!(err.contains("PreLaunchCommand"), "{err}");
    }

    #[test]
    fn unsafe_names_are_left_out() {
        let t = Tmp::new("unsafe");
        let zip = t.0.join("evil.zip");
        make_zip(
            &zip,
            &[
                ("instance.cfg", CFG),
                ("mmc-pack.json", PACK_JSON),
                ("../escape.txt", b"x"),
                ("a/../../b.txt", b"x"),
                ("con.txt", b"x"),
                (".minecraft/ok.txt", b"x"),
                (".minecraft/OK.txt", b"x"),
            ],
        );
        let p = preview_export(&zip).unwrap();
        let ships: Vec<&str> = p.ships.keys().map(String::as_str).collect();
        assert_eq!(ships, [".minecraft/ok.txt", "instance.cfg", "mmc-pack.json"]);
        assert_eq!(p.ignored.len(), 4, "{:?}", p.ignored);
    }

    #[test]
    fn instance_cfg_loses_this_pcs_settings_and_takes_the_pack_name() {
        // Java paths, play time and memory (MaxMemAlloc=6144 in CFG) are this PC's own.
        let cleaned = clean_instance_cfg(&String::from_utf8_lossy(CFG), "Friends, SMP");
        assert_eq!(
            cleaned,
            "[General]\r\nInstanceType=OneSix\r\nname=\"Friends, SMP\"\r\n"
        );
        assert_eq!(cfg_value(&cleaned, "name").as_deref(), Some("Friends, SMP"));
        assert_eq!(memory_key_in(&String::from_utf8_lossy(CFG)), Some("MaxMemAlloc"));
        assert_eq!(memory_key_in(&cleaned), None);
        // No name yet: added after [General].
        assert_eq!(clean_instance_cfg("[General]\nInstanceType=OneSix\n", "SMP"), "[General]\nname=SMP\nInstanceType=OneSix\n");
    }

    #[test]
    fn import_then_reimport_publishes_a_new_version() {
        let t = Tmp::new("import");
        let ws = Workspace::new(t.0.join("ws"));
        ws.init().unwrap();
        let zip = t.0.join("export.zip");
        export(&zip, "fov:70\n");

        let report = import_export(&ws, &zip, "smp", "Friends SMP").unwrap();
        assert!(!report.replaced);
        assert_eq!((report.files, report.left_out), (5, 5));
        let instance = pack_dir(&ws, "smp").join(INSTANCE_LOCATION);
        assert!(instance.join(".minecraft/mods/sodium.jar").is_file());
        assert!(!instance.join(".minecraft/saves").exists());
        let cfg = fs::read_to_string(instance.join("instance.cfg")).unwrap();
        assert!(cfg.contains("name=Friends SMP") && !cfg.contains("JavaPath"), "{cfg}");
        assert!(!ws.root.join("import-staging").exists());

        // The owner sets a server; the pack publishes with its Minecraft block.
        let pack_json = pack_dir(&ws, "smp").join("pack.json");
        let mut config: PackConfig = serde_json::from_slice(&fs::read(&pack_json).unwrap()).unwrap();
        assert_eq!(config.experience, Experience::Minecraft);
        config.server = Some("play.example.com".into());
        config.description = "Our server".into();
        fs::write(&pack_json, serde_json::to_vec(&config).unwrap()).unwrap();
        let opts = PublishOptions {
            notes: None,
            mock: ws.mock(),
            site: ws.site(),
            base_url: "http://localhost".into(),
            bump: Bump::Patch,
            only: None,
        };
        publish(&opts, &|_| {}).unwrap();
        let manifest_bytes = fs::read(ws.site().join("manifests/smp.json")).unwrap();
        let m = banada_core::manifest::Manifest::parse(&manifest_bytes).unwrap();
        minecraft::check_manifest(&m).unwrap();
        assert_eq!(m.version, "1.0.0");
        let info = m.minecraft.as_ref().unwrap();
        assert_eq!((info.loader.as_deref(), info.server.as_deref()), (Some("Fabric"), Some("play.example.com")));
        assert_eq!(m.location(INSTANCE_LOCATION).unwrap().folder.as_deref(), Some("Banada-smp"));

        // A newer export of the same instance: settings kept, next version.
        export(&zip, "fov:90\n");
        let report = import_export(&ws, &zip, "smp", "ignored for an existing pack").unwrap();
        assert!(report.replaced);
        let config: PackConfig = serde_json::from_slice(&fs::read(&pack_json).unwrap()).unwrap();
        assert_eq!((config.name.as_deref(), config.server.as_deref()), (Some("Friends SMP"), Some("play.example.com")));
        assert_eq!(fs::read_to_string(instance.join(".minecraft/options.txt")).unwrap(), "fov:90\n");
        let plans = plan(&ws.mock(), &ws.site(), Bump::Patch, &HashCache::new(), &|_| {}).unwrap();
        let p = plans.iter().find(|p| p.id == "smp").unwrap();
        assert!(matches!(&p.state, crate::PackState::Modified { next, .. } if next == "1.0.1"), "{:?}", p.state);
        assert!(p.problems.iter().all(|p| !p.is_error()), "{:?}", p.problems);

        // An id taken by another kind of pack is refused.
        fs::create_dir_all(ws.mock().join("some-game").join("taken")).unwrap();
        assert!(import_export(&ws, &zip, "taken", "X").is_err());
    }

    #[test]
    fn a_failed_import_leaves_the_pack_as_it_was() {
        let t = Tmp::new("failed");
        let ws = Workspace::new(t.0.join("ws"));
        ws.init().unwrap();
        let zip = t.0.join("export.zip");
        export(&zip, "fov:70\n");
        import_export(&ws, &zip, "smp", "SMP").unwrap();
        let not_export = t.0.join("other.zip");
        make_zip(&not_export, &[("a.txt", b"x")]);
        assert!(import_export(&ws, &not_export, "smp", "SMP").is_err());
        let options = pack_dir(&ws, "smp").join(INSTANCE_LOCATION).join(".minecraft/options.txt");
        assert_eq!(fs::read_to_string(options).unwrap(), "fov:70\n");
    }
}

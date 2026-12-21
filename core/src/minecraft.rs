//! Minecraft packs: a Prism Launcher instance that Banada installs and
//! updates as a pack.
//!
//! The owner exports his Prism instance as a zip; the admin tool unpacks it
//! into the pack's `INSTANCE` folder (leaving out what must never ship) and
//! publishes it file by file. On a friend's PC every file goes into one
//! folder, `Banada-<pack id>` inside Prism's instances folder, through the
//! same journaled installer as mods.
//!
//! Paths in a Minecraft manifest are relative to the instance folder, so
//! they look like `instance.cfg`, `mmc-pack.json` and `.minecraft/mods/x.jar`
//! (`minecraft/` in instances made by newer Prism versions).

use serde::{Deserialize, Serialize};

use std::{collections::BTreeSet, path::Path};

use crate::{
    error::{Error, Result},
    install::hash_file,
    manifest::{LocationKind, Manifest},
    paths::Places,
    receipt::Receipt,
};

/// The pack folder (location) that holds the instance.
pub const INSTANCE_LOCATION: &str = "INSTANCE";

/// Prism's list of the instance's components (Minecraft, the mod loader, ...).
pub const PACK_FILE: &str = "mmc-pack.json";
/// Prism's settings for one instance (name, memory, ...).
pub const INSTANCE_CFG: &str = "instance.cfg";

/// The folder Banada's instance for this pack lives in, inside Prism's
/// instances folder. Its name is also the instance's id for `prismlauncher -l`.
pub fn instance_folder_name(pack_id: &str) -> String {
    format!("Banada-{pack_id}")
}

/// What the client shows about a Minecraft pack, and how it launches it.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct MinecraftInfo {
    /// e.g. "1.21.1".
    pub minecraft_version: String,
    /// e.g. "Fabric", "NeoForge". `None`: plain Minecraft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
    /// A server to join when the game starts ("host" or "host:port").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Who made the pack, as its owner wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

impl MinecraftInfo {
    /// "Minecraft 1.21.1 · Fabric 0.16.5" (the loader part only if there is one).
    pub fn summary(&self) -> String {
        let mut s = format!("Minecraft {}", self.minecraft_version);
        if let Some(loader) = &self.loader {
            s.push_str(" · ");
            s.push_str(loader);
            if let Some(v) = &self.loader_version {
                s.push(' ');
                s.push_str(v);
            }
        }
        s
    }
}

/// Settings in `instance.cfg` that make Prism run something on the player's
/// PC (commands before, around or after the game, Java arguments such as
/// `-javaagent`, environment variables). The server sends data, never
/// instructions to run, so a pack never carries them.
pub const RUNS_COMMANDS: &[&str] = &[
    "OverrideCommands",
    "PreLaunchCommand",
    "WrapperCommand",
    "PostExitCommand",
    "OverrideJavaArgs",
    "JvmArgs",
    "OverrideEnv",
    "Env",
];

/// The first key in an `instance.cfg` text that would run something
/// (`RUNS_COMMANDS`), if any.
pub fn command_key_in(instance_cfg: &str) -> Option<&'static str> {
    instance_cfg.lines().find_map(|line| {
        let key = line.split_once('=')?.0.trim();
        RUNS_COMMANDS.iter().copied().find(|k| k.eq_ignore_ascii_case(key))
    })
}

/// Is `server` usable as a Minecraft server address: `host` or `host:port`,
/// letters, digits, dots and dashes only? It is handed to Prism on its
/// command line, so nothing that could read as an option gets through.
pub fn is_server_address(server: &str) -> bool {
    let (host, port) = match server.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (server, None),
    };
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['-', '.']);
    let port_ok = port.is_none_or(|p| p.parse::<u16>().is_ok_and(|n| n > 0));
    host_ok && port_ok
}

/// Read the Minecraft version and mod loader from Prism's `mmc-pack.json`.
/// (`server` is left empty: it isn't part of the instance.)
pub fn read_pack_file(bytes: &[u8]) -> std::result::Result<MinecraftInfo, String> {
    #[derive(Deserialize)]
    struct Component {
        uid: String,
        #[serde(default)]
        version: Option<String>,
        /// Older files only have this one.
        #[serde(default, rename = "cachedVersion")]
        cached_version: Option<String>,
    }
    #[derive(Deserialize)]
    struct PackFile {
        components: Vec<Component>,
    }
    let pack: PackFile =
        serde_json::from_slice(bytes).map_err(|e| format!("{PACK_FILE} can't be read: {e}"))?;
    let version_of = |c: &Component| {
        c.version
            .clone()
            .or_else(|| c.cached_version.clone())
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let mut info = MinecraftInfo::default();
    for c in &pack.components {
        if c.uid == "net.minecraft" {
            info.minecraft_version = version_of(c).unwrap_or_default();
        } else if let Some(name) = loader_name(&c.uid) {
            // The first loader wins (an instance has at most one).
            if info.loader.is_none() {
                info.loader = Some(name.to_owned());
                info.loader_version = version_of(c);
            }
        }
    }
    if info.minecraft_version.is_empty() {
        return Err(format!("{PACK_FILE} doesn't say which Minecraft version the instance uses"));
    }
    Ok(info)
}

/// The display name of a mod loader, by its Prism component id.
fn loader_name(uid: &str) -> Option<&'static str> {
    Some(match uid {
        "net.fabricmc.fabric-loader" => "Fabric",
        "org.quiltmc.quilt-loader" => "Quilt",
        "net.neoforged" => "NeoForge",
        "net.minecraftforge" => "Forge",
        "com.mumfrey.liteloader" => "LiteLoader",
        _ => return None,
    })
}

/// Is this path (relative to the instance folder) something that is never
/// shipped or touched? Each player's own things: worlds and their backups,
/// screenshots, logs, crash reports, Distant Horizons data, map and waypoint
/// data (JourneyMap, Xaero), the names and chat commands they've seen.
/// Settings stay in: options (keybinds, video), mod configs, resource packs,
/// shader packs. Compared ignoring case, as Windows does.
pub fn never_shipped(instance_path: &str) -> bool {
    let parts: Vec<String> = instance_path.split('/').map(str::to_ascii_lowercase).collect();
    // Inside the game folder (`.minecraft/` or `minecraft/`)?
    let game = match parts.first().map(String::as_str) {
        Some(".minecraft" | "minecraft") => &parts[1..],
        _ => &parts[..],
    };
    if let Some(first) = game.first().filter(|_| game.len() > 1) {
        // Folders. (`xaero/` holds Xaero's map and waypoints; its settings
        // are in `config/`.)
        if matches!(
            first.as_str(),
            "saves" | "screenshots" | "logs" | "crash-reports" | "backups" | "xaero" | "xaerowaypoints" | "xaeroworldmap"
        ) {
            return true;
        }
        // JourneyMap's maps and waypoints (its settings in `journeymap/config` ship).
        if first == "journeymap" && game.get(1).is_some_and(|p| p == "data") && game.len() > 2 {
            return true;
        }
    }
    // Files in the game folder: player names and UUIDs seen, chat commands typed.
    if let [name] = game {
        if matches!(name.as_str(), "usercache.json" | "usernamecache.json" | "command_history.txt") {
            return true;
        }
    }
    // Distant Horizons keeps its data for servers in its own folder, and for
    // worlds in `DistantHorizons.sqlite` (plus its -wal/-shm/-journal files).
    if parts.iter().any(|p| p == "distant_horizons_server_data") {
        return true;
    }
    parts
        .last()
        .is_some_and(|name| name.starts_with("distanthorizons") && name.contains(".sqlite"))
}

/// The lines of `instance.cfg` that say how much memory the game gets. Packs
/// ship without them (the admin takes them out: they are sized for the
/// owner's PC).
const MEMORY_KEYS: &[&str] = &["OverrideMemory", "MinMemAlloc", "MaxMemAlloc", "PermGen"];

/// The memory in MB to suggest for a PC with `installed_mb` of it, if more
/// than Prism would pick by itself is worth it. Windows reports a little less
/// than what was bought, so the limits sit under 16 and 12 GB.
fn suggested_memory_mb(installed_mb: u64) -> Option<u32> {
    match installed_mb {
        15_000.. => Some(8192),
        11_000.. => Some(6144),
        _ => None,
    }
}

/// `installed` (the pack's `instance.cfg`, just put in place) with the
/// player's memory setting. `before` is the file it replaced, if there was
/// one: its memory lines are kept, a turned-off setting too. A player who has
/// none gets a suggestion for their PC, unless Prism's general setting
/// (`prism_cfg`, its `prismlauncher.cfg`) already gives as much.
pub fn with_memory(installed: &str, before: Option<&str>, prism_cfg: &str, installed_mb: u64) -> String {
    let is_memory = |line: &str| {
        line.split_once('=').is_some_and(|(k, _)| MEMORY_KEYS.iter().any(|m| m.eq_ignore_ascii_case(k.trim())))
    };
    let mut memory: Vec<String> = before.unwrap_or_default().lines().filter(|l| is_memory(l)).map(str::to_owned).collect();
    if memory.is_empty() {
        let general = crate::detect::prism::cfg_value(prism_cfg, "MaxMemAlloc").and_then(|v| v.trim().parse::<u32>().ok());
        match suggested_memory_mb(installed_mb) {
            Some(mb) if general.is_none_or(|g| g < mb) => {
                memory = vec!["OverrideMemory=true".into(), "MinMemAlloc=512".into(), format!("MaxMemAlloc={mb}")];
            }
            _ => return installed.to_owned(),
        }
    }
    let newline = if installed.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<&str> = installed.lines().filter(|l| !is_memory(l)).collect();
    // Right after the [General] header if there is one, else at the top.
    let at = out.iter().position(|l| l.trim() == "[General]").map_or(0, |i| i + 1);
    out.splice(at..at, memory.iter().map(String::as_str));
    let mut s = out.join(newline);
    s.push_str(newline);
    s
}

/// Is this pack file a setting the player may keep their own version of
/// when updating (keybinds and video in `options.txt`, mod configs, the
/// server list)? Everything else (mods, resource and shader packs, Prism's
/// instance files) always takes the pack's version.
pub fn is_setting(instance_path: &str) -> bool {
    let parts: Vec<String> = instance_path.split('/').map(str::to_ascii_lowercase).collect();
    let game = match parts.first().map(String::as_str) {
        Some(".minecraft" | "minecraft") => &parts[1..],
        // Prism's own files sit outside the game folder: never optional.
        _ => return false,
    };
    match game {
        [name] => (name.starts_with("options") && name.ends_with(".txt")) || name == "servers.dat",
        [first, second, ..] => {
            matches!(first.as_str(), "config" | "defaultconfigs") || (first == "journeymap" && second == "config")
        }
        _ => false,
    }
}

/// The settings files (`is_setting`) of a new version that the player has
/// changed: on disk, different from the pack's new version and from what
/// Banada put there last time. On update they choose, file by file, whether
/// to keep theirs. Paths as in the manifest, in its order.
pub fn changed_settings(m: &Manifest, previous: Option<&Receipt>, places: &Places) -> Vec<String> {
    m.files
        .iter()
        .filter(|f| f.location.eq_ignore_ascii_case(INSTANCE_LOCATION) && is_setting(f.path.as_str()))
        .filter(|f| {
            let Ok(target) = places.resolve(&f.location, &f.path) else { return false };
            let Ok(current) = hash_file(&target) else { return false };
            if current == f.sha256 {
                return false;
            }
            // Still exactly what Banada installed: the player didn't touch it.
            let ours = previous.and_then(|r| {
                r.files.iter().find(|o| {
                    o.location.eq_ignore_ascii_case(&f.location) && o.path.as_str().eq_ignore_ascii_case(f.path.as_str())
                })
            });
            !ours.is_some_and(|o| o.installed_sha256 == current)
        })
        .map(|f| f.path.as_str().to_owned())
        .collect()
}

/// The manifest without the settings the player chose to keep their own
/// version of. Only settings (`is_setting`) can be left out; anything else
/// in `keep` is ignored. The installer then leaves a kept file as it is
/// (it was changed since Banada put it there), and so does removal.
pub fn keeping(m: &Manifest, keep: &BTreeSet<String>) -> Manifest {
    let keep: BTreeSet<String> = keep.iter().map(|p| p.to_ascii_lowercase()).collect();
    let mut m = m.clone();
    m.files.retain(|f| {
        !(f.location.eq_ignore_ascii_case(INSTANCE_LOCATION)
            && is_setting(f.path.as_str())
            && keep.contains(&f.path.as_str().to_ascii_lowercase()))
    });
    m
}

/// A pack's file (`path` in the instance, found at `on_disk`) isn't as Banada
/// installed it. Is that just the game, Prism or the player using it, rather
/// than damage? Settings change as they are used; Prism writes play time and
/// memory into `instance.cfg`, and notes of its own into `mmc-pack.json`
/// (fine while it still names the pack's versions). A file left blank, as a
/// crash can, is always damage. Mods never change by themselves.
pub fn is_normal_change(path: &str, on_disk: &Path, info: &MinecraftInfo) -> bool {
    let Ok(bytes) = std::fs::read(on_disk) else { return false };
    if bytes.iter().all(|b| matches!(b, 0 | b' ' | b'\r' | b'\n')) {
        return false;
    }
    if path.eq_ignore_ascii_case(PACK_FILE) {
        return read_pack_file(&bytes).is_ok_and(|now| {
            (now.minecraft_version, now.loader, now.loader_version)
                == (info.minecraft_version.clone(), info.loader.clone(), info.loader_version.clone())
        });
    }
    path.eq_ignore_ascii_case(INSTANCE_CFG) || is_setting(path)
}

/// The manifest without the files a repair leaves as they are (`leave`:
/// paths in the instance that `is_normal_change` accepted). As with
/// `keeping`, the installer then keeps the changed file and its record.
pub fn leaving(m: &Manifest, leave: &BTreeSet<String>) -> Manifest {
    let leave: BTreeSet<String> = leave.iter().map(|p| p.to_ascii_lowercase()).collect();
    let mut m = m.clone();
    m.files.retain(|f| !leave.contains(&f.path.as_str().to_ascii_lowercase()));
    m
}

/// Everything a client checks before installing a Minecraft manifest, on
/// top of `Manifest::validate`: one location, Banada's own instance folder
/// (so no other instance can ever be touched), nothing from the never-ship
/// list, and the files Prism needs.
pub fn check_manifest(m: &Manifest) -> Result<()> {
    let bad = |why: &str| Err(Error::InvalidManifest(format!("Minecraft pack `{}`: {why}", m.id)));
    let Some(info) = &m.minecraft else {
        return bad("it doesn't say which Minecraft version it is for");
    };
    if info.minecraft_version.trim().is_empty() {
        return bad("it doesn't say which Minecraft version it is for");
    }
    if info.server.as_deref().is_some_and(|s| !is_server_address(s)) {
        return bad("its server address isn't one");
    }
    let mut used = m.used_locations();
    let (Some((key, location)), None) = (used.next(), used.next()) else {
        return bad("its files must all go in one instance folder");
    };
    if location.kind != LocationKind::PrismInstance
        || location.folder.as_deref() != Some(instance_folder_name(&m.id).as_str())
    {
        return bad(&format!("location `{key}` must be Banada's own instance folder"));
    }
    if let Some(f) = m.files.iter().find(|f| never_shipped(f.path.as_str())) {
        return bad(&format!("{} is the player's own (worlds, logs, ...) and is never installed", f.path.as_str()));
    }
    for needed in [PACK_FILE, INSTANCE_CFG] {
        if !m.files.iter().any(|f| f.path.as_str().eq_ignore_ascii_case(needed)) {
            return bad(&format!("it has no {needed}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_and_loaders() {
        let json = br#"{"formatVersion": 1, "components": [
            {"uid": "org.lwjgl3", "version": "3.3.3"},
            {"uid": "net.minecraft", "version": "1.21.1", "important": true},
            {"uid": "net.fabricmc.intermediary", "version": "1.21.1"},
            {"uid": "net.fabricmc.fabric-loader", "version": "0.16.5"}
        ]}"#;
        let info = read_pack_file(json).unwrap();
        assert_eq!(info.minecraft_version, "1.21.1");
        assert_eq!(info.loader.as_deref(), Some("Fabric"));
        assert_eq!(info.loader_version.as_deref(), Some("0.16.5"));
        assert_eq!(info.summary(), "Minecraft 1.21.1 · Fabric 0.16.5");

        let old = br#"{"components": [{"uid": "net.minecraft", "cachedVersion": "1.12.2"},
            {"uid": "net.minecraftforge", "cachedVersion": "14.23.5.2860"}]}"#;
        let info = read_pack_file(old).unwrap();
        assert_eq!((info.minecraft_version.as_str(), info.loader.as_deref()), ("1.12.2", Some("Forge")));

        let vanilla = read_pack_file(br#"{"components": [{"uid": "net.minecraft", "version": "1.20.4"}]}"#).unwrap();
        assert_eq!(vanilla.summary(), "Minecraft 1.20.4");
        assert!(read_pack_file(br#"{"components": []}"#).is_err());
        assert!(read_pack_file(b"not json").is_err());
    }

    #[test]
    fn the_players_own_things_never_ship() {
        for p in [
            ".minecraft/saves/World/level.dat",
            "minecraft/saves/World/level.dat",
            ".minecraft/Screenshots/a.png",
            ".minecraft/logs/latest.log",
            ".minecraft/crash-reports/crash.txt",
            ".minecraft/Distant_Horizons_server_data/srv/DistantHorizons.sqlite",
            ".minecraft/Distant_Horizons_server_data/x.txt",
            ".minecraft/data/DistantHorizons.sqlite-wal",
            "saves/x",
            ".minecraft/backups/World-2026.zip",
            "minecraft/journeymap/data/sp/World/waypoints/home.json",
            "minecraft/XaeroWaypoints/Multiplayer_x/mw.txt",
            "minecraft/XaeroWorldMap/x/region.zip",
            "minecraft/xaero/minimap/x/waypoints.txt",
            "minecraft/usercache.json",
            ".minecraft/usernamecache.json",
            "minecraft/command_history.txt",
        ] {
            assert!(never_shipped(p), "{p}");
        }
        for p in [
            "instance.cfg",
            "mmc-pack.json",
            ".minecraft/options.txt",
            ".minecraft/mods/distanthorizons-2.2.jar",
            ".minecraft/config/DistantHorizons.toml",
            ".minecraft/saves.txt",
            ".minecraft/logs", // a file called logs, not the folder
            // Settings, packs and shaders always ship.
            "minecraft/options.txt",
            "minecraft/optionsshaders.txt",
            "minecraft/config/iris.properties",
            "minecraft/config/xaerominimap.txt",
            "minecraft/journeymap/config/5.9/journeymap.core.config",
            "minecraft/resourcepacks/Faithful.zip",
            "minecraft/shaderpacks/BSL.zip",
            "minecraft/config/jei/blacklist.cfg",
        ] {
            assert!(!never_shipped(p), "{p}");
        }
    }

    fn manifest(folder: &str, files: &[&str], info: bool) -> Manifest {
        let sha = "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4";
        let files: Vec<String> = files
            .iter()
            .map(|p| format!(r#"{{"location":"INSTANCE","path":"{p}","size":1,"sha256":"{sha}"}}"#))
            .collect();
        let mc = if info { r#","minecraft":{"minecraft_version":"1.21.1"}"# } else { "" };
        let json = format!(
            r#"{{"schema_version":3,"id":"mc","game_id":"minecraft","name":"MC","version":"1.0.0",
            "locations":{{"INSTANCE":{{"kind":"prism_instance","folder":"{folder}"}}}},"files":[{}]{mc}}}"#,
            files.join(",")
        );
        Manifest::parse(json.as_bytes()).unwrap()
    }

    #[test]
    fn a_minecraft_manifest_is_checked() {
        let ok = ["instance.cfg", "mmc-pack.json", ".minecraft/options.txt"];
        let m = manifest("Banada-mc", &ok, true);
        check_manifest(&m).unwrap();
        assert_eq!(m.location("INSTANCE").unwrap().kind, LocationKind::PrismInstance);
        // Round trips with its Minecraft block.
        let back = Manifest::parse(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(back, m);

        // Another instance's folder is refused.
        assert!(check_manifest(&manifest("SomeoneElse", &ok, true)).is_err());
        assert!(check_manifest(&manifest("Banada-mc", &ok, false)).is_err());
        assert!(check_manifest(&manifest("Banada-mc", &["instance.cfg", ".minecraft/x"], true)).is_err());
        let saves = ["instance.cfg", "mmc-pack.json", ".minecraft/saves/w/level.dat"];
        assert!(check_manifest(&manifest("Banada-mc", &saves, true)).is_err());
    }

    #[test]
    fn an_instance_location_needs_one_folder_name() {
        let parse = |folder: &str| {
            let json = format!(
                r#"{{"schema_version":3,"id":"mc","game_id":"minecraft","name":"MC","version":"1.0.0",
                "locations":{{"INSTANCE":{{"kind":"prism_instance"{folder}}}}},"files":[]}}"#
            );
            Manifest::parse(json.as_bytes())
        };
        assert!(parse(r#","folder":"Banada-mc""#).is_ok());
        assert!(parse("").is_err());
        assert!(parse(r#","folder":"a/b""#).is_err());
        assert!(parse(r#","folder":"..""#).is_err());
    }

    // ------------------------------------------------- installing an instance ---

    use crate::{
        install::{install, DirBlobSource, InstallContext},
        manifest::Sha256,
        paths::{KnownFolders, Places, System},
        receipt, uninstall,
    };
    use std::{collections::BTreeMap, fs, path::PathBuf, sync::atomic::AtomicBool};

    struct Env {
        base: PathBuf,
        instances: PathBuf,
        blobs: PathBuf,
        data: PathBuf,
    }

    impl Env {
        fn new(name: &str) -> Self {
            let base = std::env::temp_dir().join(format!("banada-test-mc-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(base.join("instances")).unwrap();
            Env { instances: base.join("instances"), blobs: base.join("blobs"), data: base.join("data"), base }
        }

        /// A manifest for `files` (path, content), with each blob on the "server".
        fn pack(&self, version: &str, files: &[(&str, &str)]) -> Manifest {
            let mut entries = Vec::new();
            for (path, body) in files {
                let sha = Sha256::of_bytes(body.as_bytes());
                let dir = self.blobs.join(sha.prefix());
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join(sha.to_hex()), body).unwrap();
                entries.push(format!(
                    r#"{{"location":"INSTANCE","path":"{path}","size":{},"sha256":"{sha}"}}"#,
                    body.len()
                ));
            }
            let json = format!(
                r#"{{"schema_version":3,"id":"mc","game_id":"minecraft","name":"MC","version":"{version}",
                "locations":{{"INSTANCE":{{"kind":"prism_instance","folder":"Banada-mc"}}}},
                "files":[{}],"minecraft":{{"minecraft_version":"1.21.1","loader":"Fabric"}}}}"#,
                entries.join(",")
            );
            let m = Manifest::parse(json.as_bytes()).unwrap();
            check_manifest(&m).unwrap();
            m
        }

        fn install(&self, m: &Manifest) -> receipt::Receipt {
            let system = System {
                known: KnownFolders::default(),
                env_var: Box::new(|_| None),
                steam_library: Box::new(|_| None),
            };
            let chosen = BTreeMap::from([(INSTANCE_LOCATION.to_owned(), self.instances.clone())]);
            let places = Places::for_manifest(m, &system, &chosen).unwrap();
            let previous = receipt::load(&self.data, &m.id).unwrap();
            let cancel = AtomicBool::new(false);
            let ctx = InstallContext {
                places: &places,
                data_dir: &self.data,
                blobs: &DirBlobSource(self.blobs.clone()),
                cancel: &cancel,
                on_progress: &|_| {},
            };
            install(&ctx, m, Sha256::of_bytes(m.version.as_bytes()), previous).unwrap()
        }

        fn instance(&self) -> PathBuf {
            self.instances.join("Banada-mc")
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn settings_are_what_a_player_may_keep() {
        for p in [
            "minecraft/options.txt",
            ".minecraft/optionsof.txt",
            "minecraft/optionsshaders.txt",
            "minecraft/servers.dat",
            "minecraft/config/sodium-options.json",
            "minecraft/config/jei/blacklist.cfg",
            "minecraft/defaultconfigs/x.toml",
            "minecraft/journeymap/config/5.9/journeymap.core.config",
        ] {
            assert!(is_setting(p), "{p}");
        }
        for p in [
            "instance.cfg",
            "mmc-pack.json",
            "options.txt",
            "minecraft/mods/a.jar",
            "minecraft/resourcepacks/Faithful.zip",
            "minecraft/shaderpacks/BSL.zip",
            "minecraft/config", // a file, not the folder
            "minecraft/kubejs/server_scripts/a.js",
        ] {
            assert!(!is_setting(p), "{p}");
        }
    }

    const BASE: [(&str, &str); 2] = [("instance.cfg", "InstanceType=OneSix\n"), ("mmc-pack.json", "{}")];

    #[test]
    fn the_pack_wins_on_update_and_the_players_things_stay() {
        let env = Env::new("update");
        // Another instance of the friend's, which must never be touched.
        let other = env.instances.join("My Survival");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("instance.cfg"), "name=Mine\n").unwrap();

        let mut v1: Vec<(&str, &str)> = BASE.to_vec();
        v1.extend([(".minecraft/options.txt", "fov:70\n"), (".minecraft/mods/a.jar", "A"), (".minecraft/config/c.toml", "c=1")]);
        let r1 = env.install(&env.pack("1.0.0", &v1));
        assert_eq!(r1.location(INSTANCE_LOCATION), Some(env.instance().as_path()));
        let options = env.instance().join(".minecraft/options.txt");
        assert_eq!(fs::read_to_string(&options).unwrap(), "fov:70\n");

        // The friend plays: a world, a screenshot, a changed setting, a mod of their own.
        let world = env.instance().join(".minecraft/saves/World/level.dat");
        fs::create_dir_all(world.parent().unwrap()).unwrap();
        fs::write(&world, "my world").unwrap();
        fs::write(&options, "fov:90\n").unwrap();
        fs::write(env.instance().join(".minecraft/config/c.toml"), "c=mine").unwrap();
        let own_mod = env.instance().join(".minecraft/mods/mine.jar");
        fs::write(&own_mod, "M").unwrap();

        // v2 changes options.txt, keeps c.toml as it was, swaps a.jar for b.jar.
        let mut v2: Vec<(&str, &str)> = BASE.to_vec();
        v2.extend([(".minecraft/options.txt", "fov:80\n"), (".minecraft/mods/b.jar", "B"), (".minecraft/config/c.toml", "c=1")]);
        let r2 = env.install(&env.pack("2.0.0", &v2));
        // The pack's files win, changed in the pack or not...
        assert_eq!(fs::read_to_string(&options).unwrap(), "fov:80\n");
        assert_eq!(fs::read_to_string(env.instance().join(".minecraft/config/c.toml")).unwrap(), "c=1");
        assert!(!env.instance().join(".minecraft/mods/a.jar").exists());
        // ...and the friend's own copies were backed up first.
        let backups: Vec<String> = fs::read_dir(receipt::backups_dir(&env.data, "mc"))
            .unwrap()
            .map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
            .collect();
        assert!(backups.contains(&"fov:90\n".to_owned()) && backups.contains(&"c=mine".to_owned()), "{backups:?}");
        // Their world, their own mod and the other instance are untouched.
        assert_eq!(fs::read_to_string(&world).unwrap(), "my world");
        assert!(own_mod.is_file());
        assert_eq!(fs::read_to_string(other.join("instance.cfg")).unwrap(), "name=Mine\n");

        // Uninstall takes the pack away and leaves the friend's things.
        let report = uninstall::uninstall(&env.data, &r2).unwrap();
        assert!(report.removed >= 4, "{report:?}");
        assert!(!env.instance().join(".minecraft/mods/b.jar").exists());
        assert!(!env.instance().join("mmc-pack.json").exists());
        assert_eq!(fs::read_to_string(&world).unwrap(), "my world");
        assert!(own_mod.is_file());
        assert!(other.join("instance.cfg").is_file());
    }

    #[test]
    fn a_player_can_keep_their_own_settings_on_update() {
        let env = Env::new("keep");
        let files = |options: &'static str, config: &'static str, jar: &'static str| {
            let mut v: Vec<(&str, &str)> = BASE.to_vec();
            v.extend([(".minecraft/options.txt", options), (".minecraft/config/c.toml", config), (".minecraft/mods/a.jar", jar)]);
            v
        };
        let v1 = env.pack("1.0.0", &files("key_jump:space\n", "c=1", "A"));
        let r1 = env.install(&v1);
        let places = r1.places().with(INSTANCE_LOCATION, env.instance());
        assert!(changed_settings(&v1, Some(&r1), &places).is_empty(), "nothing changed yet");

        // The friend rebinds jump, changes a mod config, and (oddly) edits a jar.
        let options = env.instance().join(".minecraft/options.txt");
        let config = env.instance().join(".minecraft/config/c.toml");
        fs::write(&options, "key_jump:c\n").unwrap();
        fs::write(&config, "c=mine").unwrap();
        fs::write(env.instance().join(".minecraft/mods/a.jar"), "edited").unwrap();

        // v2: only settings can be kept; the jar always takes the pack's version.
        let v2 = env.pack("2.0.0", &files("key_jump:space\nfov:80\n", "c=2", "A2"));
        let changed = changed_settings(&v2, Some(&r1), &places);
        assert_eq!(changed, [".minecraft/options.txt", ".minecraft/config/c.toml"]);
        // They keep their keybinds, take the pack's config.
        let keep = BTreeSet::from([".minecraft/OPTIONS.txt".to_owned(), ".minecraft/mods/a.jar".to_owned()]);
        let r2 = env.install(&keeping(&v2, &keep));
        assert_eq!(fs::read_to_string(&options).unwrap(), "key_jump:c\n");
        assert_eq!(fs::read_to_string(&config).unwrap(), "c=2");
        assert_eq!(fs::read_to_string(env.instance().join(".minecraft/mods/a.jar")).unwrap(), "A2");

        // v3 asks again about the kept file (it still differs), not the others.
        let v3 = env.pack("3.0.0", &files("key_jump:space\nfov:90\n", "c=2", "A2"));
        assert_eq!(changed_settings(&v3, Some(&r2), &places), [".minecraft/options.txt"]);

        // Removing the pack leaves the settings file they kept...
        uninstall::uninstall(&env.data, &r2).unwrap();
        assert_eq!(fs::read_to_string(&options).unwrap(), "key_jump:c\n");
        // The config they let the pack replace gets their old copy back.
        assert_eq!(fs::read_to_string(&config).unwrap(), "c=mine");
    }

    #[test]
    fn an_update_keeps_the_players_memory_setting() {
        let pack = "[General]\nname=Banada\n";
        let mine = "[General]\r\nOverrideMemory=true\r\nMaxMemAlloc=5000\r\nname=Old\r\n";
        assert_eq!(with_memory(pack, Some(mine), "", 32_000), "[General]\nOverrideMemory=true\nMaxMemAlloc=5000\nname=Banada\n");
        // Turned off on purpose: stays off, nothing is suggested.
        let off = "[General]\nOverrideMemory=false\n";
        assert_eq!(with_memory(pack, Some(off), "", 32_000), "[General]\nOverrideMemory=false\nname=Banada\n");
    }

    #[test]
    fn a_player_without_a_memory_setting_gets_one_for_their_pc() {
        let pack = "[General]\nname=Banada\n";
        let with = |mb| format!("[General]\nOverrideMemory=true\nMinMemAlloc=512\nMaxMemAlloc={mb}\nname=Banada\n");
        assert_eq!(with_memory(pack, None, "MaxMemAlloc=4096\n", 16_200), with(8192));
        assert_eq!(with_memory(pack, Some(pack), "", 12_100), with(6144));
        // Too little memory to ask for more, or Prism already gives enough.
        assert_eq!(with_memory(pack, None, "", 8_000), pack);
        assert_eq!(with_memory(pack, None, "MaxMemAlloc=10000\n", 32_000), pack);
    }

    #[test]
    fn a_repair_leaves_normal_changes_alone() {
        let dir = std::env::temp_dir().join(format!("banada-test-normal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let info = MinecraftInfo {
            minecraft_version: "26.4".into(),
            loader: Some("Fabric".into()),
            loader_version: Some("0.17.0".into()),
            server: Some("mc.example.com".into()),
            author: None,
        };
        let pack = |fabric: &str| {
            format!(
                r#"{{"components":[{{"uid":"net.minecraft","version":"26.4","cachedName":"Minecraft"}},{{"uid":"net.fabricmc.fabric-loader","version":"{fabric}"}}]}}"#
            )
        };
        let normal = |path: &str, text: &str| {
            let at = dir.join("file");
            std::fs::write(&at, text).unwrap();
            is_normal_change(path, &at, &info)
        };
        assert!(normal(".minecraft/options.txt", "fov:1"));
        assert!(normal(".minecraft/config/sodium.json", "{}"));
        assert!(normal("instance.cfg", "[General]\ntotalTimePlayed=5"));
        assert!(normal("mmc-pack.json", &pack("0.17.0")));
        // Another loader version, a mod, and a file a crash left blank.
        assert!(!normal("mmc-pack.json", &pack("0.1.0")));
        assert!(!normal(".minecraft/mods/sodium.jar", "PK"));
        assert!(!normal(".minecraft/options.txt", "\0\0\0"));
        assert!(!is_normal_change("instance.cfg", &dir.join("gone"), &info));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

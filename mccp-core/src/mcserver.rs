//! The owner's Minecraft *server* folder (the one his friends join), read for
//! the admin tool's Server page: which server it is (loader and versions, how
//! it starts, whether the EULA was accepted, `server.properties`) and the
//! mods in its `mods` folder, which can be turned off and on.
//!
//! Everything here only reads, except [`set_mod_enabled`], which renames one
//! file inside `<server>/mods` (`x.jar` <-> `x.jar.disabled`, the convention
//! servers and launchers already use). Nothing is ever written outside the
//! chosen folder, and nothing is deleted.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{Error, Result};

/// The folder of mods, inside the server folder.
pub const MODS_FOLDER: &str = "mods";
/// What a turned-off mod's file name ends with.
pub const DISABLED_SUFFIX: &str = ".disabled";

/// Most bytes read from one file inside a mod jar (a mod's metadata is a few KB).
const MAX_ENTRY_BYTES: u64 = 1024 * 1024;

// ------------------------------------------------------------------ Server ---

/// Which kind of server runs in the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loader {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Paper,
    /// Nothing recognised.
    Unknown,
}

impl Loader {
    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Paper => "Paper",
            Loader::Unknown => "Unknown",
        }
    }

    /// Does this server load mods from `mods/`?
    pub fn uses_mods(self) -> bool {
        matches!(self, Loader::Fabric | Loader::Forge | Loader::NeoForge)
    }
}

/// How the server is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// `java -jar <file>` (file name, in the server folder).
    Jar(String),
    /// A start script in the server folder (Forge and NeoForge's `run.bat`).
    Script(String),
}

/// What `eula.txt` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eula {
    Accepted,
    NotAccepted,
    /// No `eula.txt` yet (the server writes one the first time it starts).
    Missing,
}

/// `server.properties`, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    pub entries: Vec<(String, String)>,
}

impl Properties {
    /// Read the text of a `server.properties` file (Java properties: `key=value`
    /// or `key: value`, `#` and `!` comments, backslash escapes).
    pub fn parse(text: &str) -> Properties {
        let mut entries = Vec::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let mut line = line.trim_start().to_owned();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
                continue;
            }
            // A line ending in an odd number of backslashes goes on.
            while ends_with_odd_backslashes(&line) {
                line.pop();
                match lines.next() {
                    Some(next) => line.push_str(next.trim_start()),
                    None => break,
                }
            }
            let (key, value) = split_property(&line);
            entries.push((unescape(&key), unescape(value.trim_start())));
        }
        Properties { entries }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The port friends connect to (25565 when not set).
    pub fn port(&self) -> u16 {
        self.get("server-port").and_then(|p| p.trim().parse().ok()).unwrap_or(25565)
    }
}

fn ends_with_odd_backslashes(line: &str) -> bool {
    line.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1
}

/// Split at the first unescaped `=`, `:` or whitespace.
fn split_property(line: &str) -> (String, &str) {
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '=' | ':' => return (line[..i].to_owned(), &line[i + 1..]),
            c if c.is_whitespace() => {
                let rest = line[i..].trim_start();
                let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest);
                return (line[..i].to_owned(), rest);
            }
            _ => {}
        }
    }
    (line.to_owned(), "")
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(c) => out.push(c),
                    None => out.push_str(&hex),
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// Everything found out about a server folder.
#[derive(Clone, Debug)]
pub struct ServerInfo {
    pub folder: PathBuf,
    pub loader: Loader,
    pub loader_version: Option<String>,
    pub minecraft_version: Option<String>,
    /// How it would be started, when that could be worked out.
    pub launch: Option<Launch>,
    /// `.jar` files at the top of the folder (installers left out).
    pub jars: Vec<String>,
    /// Start scripts at the top of the folder (`.bat`, `.cmd`, `.sh`, `.ps1`).
    pub scripts: Vec<String>,
    pub eula: Eula,
    /// `None` until the server has run once and written it.
    pub properties: Option<Properties>,
    pub has_mods_folder: bool,
    /// Plain-English things worth knowing ("No eula.txt yet").
    pub notes: Vec<String>,
}

impl ServerInfo {
    /// Is there anything here that belongs to a Minecraft server?
    pub fn looks_like_server(&self) -> bool {
        self.loader != Loader::Unknown || self.properties.is_some() || self.eula != Eula::Missing
    }

    /// "Fabric 0.16.5 for Minecraft 1.21.1".
    pub fn summary(&self) -> String {
        let mut s = self.loader.label().to_owned();
        if let Some(v) = &self.loader_version {
            s.push(' ');
            s.push_str(v);
        }
        match (&self.minecraft_version, self.loader) {
            (Some(mc), Loader::Vanilla) => s = format!("Vanilla Minecraft {mc}"),
            (Some(mc), _) => s.push_str(&format!(" for Minecraft {mc}")),
            (None, _) => {}
        }
        s
    }
}

/// Look at a folder and say what server lives there. Reads only.
pub fn detect(folder: &Path) -> Result<ServerInfo> {
    let meta = fs::metadata(folder).map_err(|e| Error::io(folder, e))?;
    if !meta.is_dir() {
        return Err(Error::Invalid(format!("{} isn't a folder", folder.display())));
    }
    let mut jars = Vec::new();
    let mut scripts = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| Error::io(folder, e))? {
        let entry = entry.map_err(|e| Error::io(folder, e))?;
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".jar") {
            if !lower.ends_with("-installer.jar") {
                jars.push(name);
            }
        } else if [".bat", ".cmd", ".sh", ".ps1"].iter().any(|ext| lower.ends_with(ext)) {
            scripts.push(name);
        }
    }
    jars.sort_by_key(|n| n.to_ascii_lowercase());
    scripts.sort_by_key(|n| script_rank(n));

    let found = identify(folder, &jars);
    let mut minecraft_version = found.minecraft_version.clone();
    if minecraft_version.is_none() {
        minecraft_version = minecraft_version_fallback(folder, &jars);
    }

    let launch = match &found.jar {
        Some(jar) => Some(Launch::Jar(jar.clone())),
        None => scripts.first().map(|s| Launch::Script(s.clone())),
    };

    let eula = match fs::read_to_string(folder.join("eula.txt")) {
        Ok(text) => {
            let props = Properties::parse(&text);
            if props.get("eula").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
                Eula::Accepted
            } else {
                Eula::NotAccepted
            }
        }
        Err(_) => Eula::Missing,
    };
    let properties = fs::read(folder.join("server.properties"))
        .ok()
        .map(|bytes| Properties::parse(&String::from_utf8_lossy(&bytes)));
    let has_mods_folder = is_real_dir(&folder.join(MODS_FOLDER));

    let mut notes = Vec::new();
    match eula {
        Eula::Missing => notes.push("There's no eula.txt yet. The server writes one the first time it starts.".to_owned()),
        Eula::NotAccepted => notes.push("The Minecraft EULA hasn't been accepted (eula.txt), so the server won't start.".to_owned()),
        Eula::Accepted => {}
    }
    if properties.is_none() {
        notes.push("There's no server.properties yet. The server writes one the first time it starts.".to_owned());
    }
    if launch.is_none() && found.loader != Loader::Unknown {
        notes.push("Couldn't find how to start this server: no server jar or start script.".to_owned());
    }
    if found.loader.uses_mods() && !has_mods_folder {
        notes.push("There's no mods folder yet.".to_owned());
    }

    Ok(ServerInfo {
        folder: folder.to_path_buf(),
        loader: found.loader,
        loader_version: found.loader_version,
        minecraft_version,
        launch,
        jars,
        scripts,
        eula,
        properties,
        has_mods_folder,
        notes,
    })
}

/// Windows scripts first, and the usual names before others.
fn script_rank(name: &str) -> (u8, String) {
    let lower = name.to_ascii_lowercase();
    let rank = match lower.as_str() {
        "run.bat" => 0,
        "start.bat" => 1,
        "run.cmd" | "start.cmd" => 2,
        _ if lower.ends_with(".bat") || lower.ends_with(".cmd") => 3,
        _ if lower.ends_with(".ps1") => 4,
        "run.sh" | "start.sh" => 5,
        _ => 6,
    };
    (rank, lower)
}

struct Found {
    loader: Loader,
    loader_version: Option<String>,
    minecraft_version: Option<String>,
    /// The jar that starts it, if it starts from a jar.
    jar: Option<String>,
}

fn identify(folder: &Path, jars: &[String]) -> Found {
    let lower: Vec<String> = jars.iter().map(|j| j.to_ascii_lowercase()).collect();
    let jar_where = |pred: &dyn Fn(&str) -> bool| lower.iter().position(|j| pred(j)).map(|i| jars[i].clone());
    let libs = folder.join("libraries");

    // NeoForge (1.20.2 on): libraries/net/neoforged/neoforge/<version>/, started by run.bat.
    if let Some(v) = only_child_dir(&libs.join("net/neoforged/neoforge")) {
        return Found {
            loader: Loader::NeoForge,
            minecraft_version: crate::mccreate::neoforge_minecraft(&v),
            loader_version: Some(v),
            jar: None,
        };
    }
    // NeoForge for 1.20.1 kept Forge's layout: libraries/net/neoforged/forge/1.20.1-47.1.x/.
    if let Some(v) = only_child_dir(&libs.join("net/neoforged/forge")) {
        let (mc, loader) = split_mc_dash(&v);
        return Found { loader: Loader::NeoForge, minecraft_version: mc, loader_version: loader, jar: None };
    }
    // Forge 1.17 on: libraries/net/minecraftforge/forge/<mc>-<forge>/, started by run.bat.
    // Older Forge: a forge-<mc>-<forge>[-universal].jar to run.
    let forge_jar = jar_where(&|j| j.starts_with("forge-") && j.ends_with(".jar"));
    if let Some(v) = only_child_dir(&libs.join("net/minecraftforge/forge")) {
        let (mc, loader) = split_mc_dash(&v);
        return Found { loader: Loader::Forge, minecraft_version: mc, loader_version: loader, jar: forge_jar };
    }
    if let Some(jar) = forge_jar {
        let stem = strip_jar(&jar)["forge-".len()..].to_owned();
        let stem = stem.strip_suffix("-universal").or_else(|| stem.strip_suffix("-shim")).unwrap_or(&stem).to_owned();
        let (mc, loader) = split_mc_dash(&stem);
        return Found { loader: Loader::Forge, minecraft_version: mc, loader_version: loader, jar: Some(jar) };
    }
    // Fabric: the single-file launcher fabric-server-mc.<mc>-loader.<v>-launcher.<v>.jar,
    // or the installer's fabric-server-launch.jar.
    if let Some(jar) = jar_where(&|j| j.starts_with("fabric-server-mc.") && j.ends_with(".jar")) {
        let stem = strip_jar(&jar).to_owned();
        let mc = between(&stem, "fabric-server-mc.", "-loader.");
        let loader = between(&stem, "-loader.", "-launcher.");
        return Found { loader: Loader::Fabric, minecraft_version: mc, loader_version: loader, jar: Some(jar) };
    }
    let fabric_launch = jar_where(&|j| j == "fabric-server-launch.jar");
    if fabric_launch.is_some() || folder.join("fabric-server-launcher.properties").is_file() || is_real_dir(&folder.join(".fabric")) {
        let loader = only_child_dir(&libs.join("net/fabricmc/fabric-loader"));
        return Found { loader: Loader::Fabric, minecraft_version: None, loader_version: loader, jar: fabric_launch };
    }
    // Paper: paper-<mc>-<build>.jar.
    if let Some(jar) = jar_where(&|j| j.starts_with("paper-") && j.ends_with(".jar")) {
        let stem = strip_jar(&jar)["paper-".len()..].to_owned();
        let (mc, build) = match stem.rsplit_once('-') {
            Some((mc, build)) if build.chars().all(|c| c.is_ascii_digit()) => (Some(mc.to_owned()), Some(build.to_owned())),
            _ => (None, None),
        };
        return Found { loader: Loader::Paper, minecraft_version: mc, loader_version: build, jar: Some(jar) };
    }
    // Vanilla: server.jar or minecraft_server.<mc>.jar.
    if let Some(jar) = jar_where(&|j| j.starts_with("minecraft_server.") && j.ends_with(".jar")) {
        let mc = strip_jar(&jar)["minecraft_server.".len()..].to_owned();
        return Found { loader: Loader::Vanilla, minecraft_version: Some(mc), loader_version: None, jar: Some(jar) };
    }
    if let Some(jar) = jar_where(&|j| j == "server.jar") {
        return Found { loader: Loader::Vanilla, minecraft_version: None, loader_version: None, jar: Some(jar) };
    }
    Found { loader: Loader::Unknown, minecraft_version: None, loader_version: None, jar: None }
}

/// Minecraft's version from other clues: `version.json` inside `server.jar`
/// (1.14 on), Fabric's downloaded copy, Forge's libraries, or `versions/<mc>/`.
fn minecraft_version_fallback(folder: &Path, jars: &[String]) -> Option<String> {
    if let Some(jar) = jars.iter().find(|j| j.eq_ignore_ascii_case("server.jar")) {
        if let Some(v) = jar_version_json(&folder.join(jar)) {
            return Some(v);
        }
    }
    // Fabric's launcher keeps the vanilla server as .fabric/server/<mc>-server.jar.
    if let Ok(entries) = fs::read_dir(folder.join(".fabric/server")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(mc) = name.strip_suffix("-server.jar") {
                return Some(mc.to_owned());
            }
        }
    }
    if let Some(v) = only_child_dir(&folder.join("libraries/net/minecraft/server")) {
        return split_mc_dash(&v).0;
    }
    only_child_dir(&folder.join("versions"))
}

/// `{"id": "1.21.4", ...}` from a server jar's `version.json`.
fn jar_version_json(jar: &Path) -> Option<String> {
    #[derive(Deserialize)]
    struct Version {
        id: Option<String>,
        name: Option<String>,
    }
    let bytes = read_jar_entry(jar, "version.json")?;
    let v: Version = serde_json::from_slice(&bytes).ok()?;
    v.id.or(v.name)
}

/// "1.20.1-47.2.0" -> ("1.20.1", "47.2.0").
fn split_mc_dash(s: &str) -> (Option<String>, Option<String>) {
    match s.split_once('-') {
        Some((mc, rest)) if !mc.is_empty() && !rest.is_empty() => (Some(mc.to_owned()), Some(rest.to_owned())),
        _ => (Some(s.to_owned()).filter(|s| !s.is_empty()), None),
    }
}

fn between(s: &str, start: &str, end: &str) -> Option<String> {
    let after = &s[s.find(start)? + start.len()..];
    let value = match after.find(end) {
        Some(i) => &after[..i],
        None => after,
    };
    Some(value.to_owned()).filter(|v| !v.is_empty())
}

fn strip_jar(name: &str) -> &str {
    &name[..name.len() - ".jar".len()]
}

/// The name of the one folder inside `dir` (the newest-looking when there are
/// several, as after an update), ignoring files.
fn only_child_dir(dir: &Path) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by_key(|a| version_key(a));
    names.pop()
}

/// Sort "1.20.10" after "1.20.9".
fn version_key(s: &str) -> Vec<(u64, String)> {
    s.split(['.', '-', '+', '_'])
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            (digits.parse().unwrap_or(0), part[digits.len()..].to_owned())
        })
        .collect()
}

/// A folder that is really there (not a link to somewhere else).
fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

// -------------------------------------------------------------------- Mods ---

/// Which loader a mod is written for, from the metadata file in its jar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModKind {
    Fabric,
    Forge,
    NeoForge,
}

impl ModKind {
    pub fn label(self) -> &'static str {
        match self {
            ModKind::Fabric => "Fabric",
            ModKind::Forge => "Forge",
            ModKind::NeoForge => "NeoForge",
        }
    }
}

/// One jar in `mods/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModInfo {
    /// The file name in `mods/` (with `.disabled` when turned off).
    pub file: String,
    pub enabled: bool,
    pub size: u64,
    /// The mod's id from its metadata.
    pub id: Option<String>,
    /// Display name from its metadata, else the file name without `.jar`.
    pub name: String,
    pub version: Option<String>,
    /// Loaders it has metadata for (empty: none could be read).
    pub kinds: Vec<ModKind>,
    /// Fabric's `environment`: "client", "server" or "*" (`None`: not said).
    pub environment: Option<String>,
}

impl ModInfo {
    /// Only for players' games: a server doesn't load it.
    pub fn client_only(&self) -> bool {
        self.environment.as_deref() == Some("client")
    }

    /// Only for servers: players don't need it.
    pub fn server_only(&self) -> bool {
        self.environment.as_deref() == Some("server")
    }

    /// Whether it suits a server of `loader`: `None` when that can't be told.
    pub fn fits(&self, loader: Loader) -> Option<bool> {
        if self.kinds.is_empty() || !loader.uses_mods() {
            return None;
        }
        Some(self.kinds.iter().any(|k| match (loader, k) {
            (Loader::Fabric, ModKind::Fabric) => true,
            (Loader::Forge, ModKind::Forge) => true,
            // NeoForge for 1.20.1 still reads Forge's mods.toml.
            (Loader::NeoForge, ModKind::NeoForge | ModKind::Forge) => true,
            _ => false,
        }))
    }
}

/// Every `.jar` and `.jar.disabled` in `<server>/mods`, by name. A missing
/// folder is an empty list. Reads only.
pub fn list_mods(server: &Path) -> Result<Vec<ModInfo>> {
    list_mods_in(&server.join(MODS_FOLDER))
}

/// Every mod jar in a mods folder (a server's, or a player pack's).
pub fn list_mods_in(dir: &Path) -> Result<Vec<ModInfo>> {
    let dir = dir.to_path_buf();
    let meta = match fs::symlink_metadata(&dir) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io(&dir, e)),
    };
    if !meta.is_dir() {
        return Err(Error::Invalid(format!("{} isn't a plain folder", dir.display())));
    }
    let mut mods = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))? {
        let entry = entry.map_err(|e| Error::io(&dir, e))?;
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_file() {
            continue;
        }
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(enabled) = mod_state(&file) else { continue };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        mods.push(read_mod(&entry.path(), file, enabled, size));
    }
    mods.sort_by_key(|m| (m.name.to_lowercase(), m.file.to_lowercase()));
    Ok(mods)
}

/// One jar's metadata, read as if it were called `file` (`None` when that
/// isn't a mod's name). For jars stored under another name.
pub fn read_mod_as(path: &Path, file: &str) -> Option<ModInfo> {
    let enabled = mod_state(file)?;
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Some(read_mod(path, file.to_owned(), enabled, size))
}

/// `Some(true)` for `x.jar`, `Some(false)` for `x.jar.disabled`, else `None`.
fn mod_state(file: &str) -> Option<bool> {
    let lower = file.to_ascii_lowercase();
    if lower.ends_with(".jar") && lower.len() > 4 {
        Some(true)
    } else if lower.ends_with(".jar.disabled") && lower.len() > 13 {
        Some(false)
    } else {
        None
    }
}

fn file_stem(file: &str) -> String {
    let lower = file.to_ascii_lowercase();
    let cut = if lower.ends_with(".jar.disabled") { 13 } else { 4 };
    file[..file.len() - cut].to_owned()
}

fn read_mod(path: &Path, file: String, enabled: bool, size: u64) -> ModInfo {
    let mut info = ModInfo { name: file_stem(&file), file, enabled, size, id: None, version: None, kinds: Vec::new(), environment: None };
    let Some(mut archive) = File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else {
        return info;
    };
    let mut read = |name: &str| read_entry(&mut archive, name);

    let mut found: Vec<(ModKind, Meta)> = Vec::new();
    if let Some(meta) = read("fabric.mod.json").and_then(|b| fabric_meta(&b)) {
        found.push((ModKind::Fabric, meta));
    }
    let manifest_version = read("META-INF/MANIFEST.MF").and_then(|b| manifest_version(&b));
    if let Some(meta) = read("META-INF/neoforge.mods.toml").and_then(|b| toml_meta(&b, manifest_version.as_deref())) {
        found.push((ModKind::NeoForge, meta));
    }
    if let Some(meta) = read("META-INF/mods.toml").and_then(|b| toml_meta(&b, manifest_version.as_deref())) {
        found.push((ModKind::Forge, meta));
    }
    info.kinds = found.iter().map(|(k, _)| *k).collect();
    // The first one with each field wins.
    for (_, meta) in &found {
        if info.id.is_none() {
            info.id = meta.id.clone();
        }
        if info.version.is_none() {
            info.version = meta.version.clone();
        }
    }
    if let Some(name) = found.iter().find_map(|(_, m)| m.name.clone()) {
        info.name = name;
    }
    info.environment = found.iter().find_map(|(_, m)| m.environment.clone());
    info
}

/// One file from inside a jar, if it is there and not too big.
fn read_entry(archive: &mut zip::ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let entry = archive.by_name(name).ok()?;
    if entry.size() > MAX_ENTRY_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    entry.take(MAX_ENTRY_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn read_jar_entry(jar: &Path, name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(File::open(jar).ok()?).ok()?;
    read_entry(&mut archive, name)
}

#[derive(Default)]
struct Meta {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    environment: Option<String>,
}

fn clean(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn fabric_meta(bytes: &[u8]) -> Option<Meta> {
    #[derive(Deserialize)]
    struct Fabric {
        id: Option<String>,
        name: Option<String>,
        version: Option<String>,
        environment: Option<serde_json::Value>,
    }
    // Some mods ship a byte-order mark or raw newlines inside strings.
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}').replace(['\n', '\r', '\t'], " ");
    let f: Fabric = serde_json::from_str(&text).ok()?;
    let environment = f.environment.and_then(|e| e.as_str().map(|s| s.trim().to_ascii_lowercase()));
    Some(Meta { id: clean(f.id), name: clean(f.name), version: clean(f.version).filter(|v| !v.starts_with("${")), environment })
}

/// `Implementation-Version` from a jar's manifest (what `${file.jarVersion}` means).
fn manifest_version(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .find_map(|l| l.strip_prefix("Implementation-Version:"))
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// The first `[[mods]]` entry of a `mods.toml` / `neoforge.mods.toml`.
fn toml_meta(bytes: &[u8], jar_version: Option<&str>) -> Option<Meta> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut meta = match toml::from_str::<toml::Table>(text) {
        Ok(table) => {
            let first = table.get("mods")?.as_array()?.first()?.as_table()?;
            let get = |k: &str| first.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            Meta { id: clean(get("modId")), name: clean(get("displayName")), version: clean(get("version")), environment: None }
        }
        // Forge reads these leniently, so some don't parse as strict TOML.
        Err(_) => toml_meta_by_lines(text)?,
    };
    if meta.version.as_deref() == Some("${file.jarVersion}") {
        meta.version = jar_version.map(str::to_owned);
    }
    if meta.version.as_deref().is_some_and(|v| v.contains("${")) {
        meta.version = None;
    }
    Some(meta)
}

/// A forgiving reading of the first `[[mods]]` block: `key = "value"` lines,
/// skipping multi-line strings.
fn toml_meta_by_lines(text: &str) -> Option<Meta> {
    let mut meta = Meta::default();
    let mut in_mods = false;
    let mut seen_mods = false;
    let mut in_multiline: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(q) = in_multiline {
            if line.contains(q) {
                in_multiline = None;
            }
            continue;
        }
        if line.starts_with('[') {
            if line.replace(' ', "") == "[[mods]]" {
                if seen_mods {
                    break;
                }
                in_mods = true;
                seen_mods = true;
            } else {
                in_mods = false;
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        for q in ["'''", "\"\"\""] {
            if value.starts_with(q) && !value[3..].contains(q) {
                in_multiline = Some(q);
            }
        }
        if !in_mods || in_multiline.is_some() {
            continue;
        }
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'');
        let value = match quote {
            Some(q) => value[1..].split(q).next().unwrap_or("").to_owned(),
            None => continue,
        };
        match key.trim() {
            "modId" => meta.id = clean(Some(value)),
            "displayName" => meta.name = clean(Some(value)),
            "version" => meta.version = clean(Some(value)),
            _ => {}
        }
    }
    seen_mods.then_some(meta)
}

/// Turn one mod off (`x.jar` -> `x.jar.disabled`) or on again. Only renames
/// inside `<server>/mods`; `file` must be a plain file name found there. A mod
/// already in the asked-for state is left alone. Returns its new file name.
pub fn set_mod_enabled(server: &Path, file: &str, enabled: bool) -> Result<String> {
    if !is_plain_name(file) {
        return Err(Error::Invalid(format!("\"{file}\" isn't a file name in the mods folder")));
    }
    let Some(now) = mod_state(file) else {
        return Err(Error::Invalid(format!("{file} isn't a mod jar")));
    };
    let dir = server.join(MODS_FOLDER);
    if !is_real_dir(&dir) {
        return Err(Error::Invalid(format!("{} isn't a plain folder", dir.display())));
    }
    let from = dir.join(file);
    match fs::symlink_metadata(&from) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(Error::Invalid(format!("{file} in the mods folder isn't a plain file"))),
        Err(e) => return Err(Error::io(&from, e)),
    }
    if now == enabled {
        return Ok(file.to_owned());
    }
    let to_name = if enabled {
        file[..file.len() - DISABLED_SUFFIX.len()].to_owned()
    } else {
        format!("{file}{DISABLED_SUFFIX}")
    };
    let to = dir.join(&to_name);
    // On Windows a rename would replace what's there: never do that.
    if fs::symlink_metadata(&to).is_ok() {
        return Err(Error::Invalid(format!(
            "There's already a {to_name} in the mods folder, so {file} was left as it is. Move one of them out first."
        )));
    }
    fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
    Ok(to_name)
}

/// One path part: no separators, no `..`, nothing Windows treats specially.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
        && Path::new(name).file_name().is_some_and(|n| n == name)
}

/// Mods by state, for a summary line: (on, off).
pub fn count_enabled(mods: &[ModInfo]) -> (usize, usize) {
    let on = mods.iter().filter(|m| m.enabled).count();
    (on, mods.len() - on)
}

/// What to say when [`running_elsewhere`] is true.
pub const RUNNING_ELSEWHERE: &str = "The server is already running somewhere else, such as Banada Panel or start.bat. Stop it there first.";

/// The world's folder name: `level-name` in `server.properties`, or `world`.
pub fn level_name(server: &Path) -> std::io::Result<String> {
    let text = match fs::read(server.join("server.properties")) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let name = Properties::parse(&text).get("level-name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned);
    Ok(name.unwrap_or_else(|| "world".into()))
}

/// Is a Minecraft server running in this folder? A running one keeps its
/// world's `session.lock` locked. Only ask while our own server isn't running.
/// Anything that can't be told counts as "no". The file is neither made nor
/// changed, and the lock is let go at once.
pub fn running_elsewhere(server: &Path) -> bool {
    let Ok(level) = level_name(server) else { return false };
    let path = server.join(level).join("session.lock");
    let Ok(file) = fs::OpenOptions::new().read(true).write(true).open(path) else { return false };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(fs::TryLockError::WouldBlock) => true,
        // Windows' lock violation, should it come through as a plain error.
        Err(fs::TryLockError::Error(e)) => cfg!(windows) && e.raw_os_error() == Some(33),
    }
}

/// `server.properties` as a map (later keys win), for callers that want lookups only.
pub fn properties_map(p: &Properties) -> BTreeMap<String, String> {
    p.entries.iter().cloned().collect()
}

/// `server.properties` text with `changes` made: lines whose key changes are
/// rewritten in place, comments and every other line are kept as they are,
/// and new keys go at the end.
pub fn update_properties(text: &str, changes: &[(String, String)]) -> String {
    let mut done = vec![false; changes.len()];
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with('!') && !ends_with_odd_backslashes(line) {
            let (key, _) = split_property(trimmed);
            let key = unescape(&key);
            if let Some(i) = changes.iter().position(|(k, _)| *k == key) {
                if !done[i] {
                    out.push_str(&format!("{}={}\n", escape_key(&key), escape_value(&changes[i].1)));
                    done[i] = true;
                }
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    for (i, (key, value)) in changes.iter().enumerate() {
        if !done[i] {
            out.push_str(&format!("{}={}\n", escape_key(key), escape_value(value)));
        }
    }
    out
}

/// Save changed settings into `<server>/server.properties` (the old file is
/// kept as `server.properties.banada-old`). Only that file is written.
pub fn save_properties(server: &Path, changes: &[(String, String)]) -> Result<()> {
    let path = server.join("server.properties");
    let old = fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    if !old.is_empty() {
        let backup = server.join("server.properties.banada-old");
        fs::write(&backup, &old).map_err(|e| Error::io(&backup, e))?;
    }
    crate::mcprocess::write_replacing(&path, update_properties(&old, changes).as_bytes())
}

fn escape_key(key: &str) -> String {
    let mut out = String::new();
    for c in key.chars() {
        if matches!(c, '=' | ':' | ' ' | '#' | '!' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Like Java's `Properties.store`: backslashes and line breaks escaped,
/// anything past ASCII as `\uXXXX`, a leading space kept with `\ `.
fn escape_value(value: &str) -> String {
    let mut out = String::new();
    for (i, c) in value.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' ' if i == 0 => out.push_str("\\ "),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04X}", unit));
                }
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            let dir = std::env::temp_dir().join(format!("banada-mcserver-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
        fn file(&self, rel: &str, bytes: &[u8]) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        fn dir(&self, rel: &str) {
            fs::create_dir_all(self.0.join(rel)).unwrap();
        }
        fn jar(&self, rel: &str, entries: &[(&str, &str)]) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let mut w = zip::ZipWriter::new(File::create(path).unwrap());
            for (name, text) in entries {
                w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(text.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn parses_server_properties() {
        let p = Properties::parse(
            "#Minecraft server properties\n! also a comment\nmotd=A \\u00A7aGreen\\: server\nserver-port = 25570\n\
             level-name: world two\nlong=one\\\n    two\nempty=\nwhite-list=false\n",
        );
        assert_eq!(p.get("motd"), Some("A \u{a7}aGreen: server"));
        assert_eq!(p.port(), 25570);
        assert_eq!(p.get("level-name"), Some("world two"));
        assert_eq!(p.get("long"), Some("onetwo"));
        assert_eq!(p.get("empty"), Some(""));
        assert_eq!(p.entries.len(), 6);
        assert_eq!(Properties::default().port(), 25565);
        assert_eq!(properties_map(&p)["white-list"], "false");
    }

    #[test]
    fn empty_folder_is_not_a_server() {
        let t = Temp::new("empty");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Unknown);
        assert!(!info.looks_like_server());
        assert_eq!(info.eula, Eula::Missing);
        assert!(info.launch.is_none());
        assert!(detect(&t.0.join("nope")).is_err());
    }

    #[test]
    fn detects_fabric_single_file_launcher() {
        let t = Temp::new("fabric");
        t.file("fabric-server-mc.1.21.1-loader.0.16.5-launcher.1.0.1.jar", b"");
        t.file("eula.txt", b"#By changing the setting below\neula=TRUE\n");
        t.file("server.properties", b"server-port=25566\n");
        t.dir("mods");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Fabric);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.21.1"));
        assert_eq!(info.loader_version.as_deref(), Some("0.16.5"));
        assert_eq!(info.launch, Some(Launch::Jar("fabric-server-mc.1.21.1-loader.0.16.5-launcher.1.0.1.jar".into())));
        assert_eq!(info.eula, Eula::Accepted);
        assert_eq!(info.properties.as_ref().unwrap().port(), 25566);
        assert!(info.has_mods_folder);
        assert!(info.notes.is_empty(), "{:?}", info.notes);
        assert_eq!(info.summary(), "Fabric 0.16.5 for Minecraft 1.21.1");
    }

    #[test]
    fn detects_fabric_installer_layout_with_vanilla_server_jar() {
        let t = Temp::new("fabric-installer");
        t.file("fabric-server-launch.jar", b"");
        t.file("fabric-server-launcher.properties", b"serverJarPath=server.jar\n");
        t.jar("server.jar", &[("version.json", r#"{"id": "1.20.4", "name": "1.20.4"}"#)]);
        t.dir("libraries/net/fabricmc/fabric-loader/0.15.11");
        t.file("eula.txt", b"eula=false\n");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Fabric);
        assert_eq!(info.loader_version.as_deref(), Some("0.15.11"));
        assert_eq!(info.minecraft_version.as_deref(), Some("1.20.4"));
        assert_eq!(info.launch, Some(Launch::Jar("fabric-server-launch.jar".into())));
        assert_eq!(info.eula, Eula::NotAccepted);
        assert!(info.notes.iter().any(|n| n.contains("EULA")));
        assert!(info.notes.iter().any(|n| n.contains("mods folder")));
    }

    #[test]
    fn detects_modern_forge_started_by_script() {
        let t = Temp::new("forge");
        t.dir("libraries/net/minecraftforge/forge/1.20.1-47.2.0");
        t.file("run.sh", b"");
        t.file("run.bat", b"");
        t.file("user_jvm_args.txt", b"");
        t.file("forge-1.20.1-47.2.0-installer.jar", b"");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Forge);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.20.1"));
        assert_eq!(info.loader_version.as_deref(), Some("47.2.0"));
        assert_eq!(info.launch, Some(Launch::Script("run.bat".into())));
        assert!(info.jars.is_empty(), "installers aren't listed");
        assert_eq!(info.scripts, vec!["run.bat".to_owned(), "run.sh".to_owned()]);
    }

    #[test]
    fn detects_old_forge_jar() {
        let t = Temp::new("old-forge");
        t.file("forge-1.12.2-14.23.5.2860.jar", b"");
        t.file("minecraft_server.1.12.2.jar", b"");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Forge);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.12.2"));
        assert_eq!(info.loader_version.as_deref(), Some("14.23.5.2860"));
        assert_eq!(info.launch, Some(Launch::Jar("forge-1.12.2-14.23.5.2860.jar".into())));
    }

    #[test]
    fn detects_neoforge() {
        let t = Temp::new("neoforge");
        t.dir("libraries/net/neoforged/neoforge/21.1.9");
        t.dir("libraries/net/neoforged/neoforge/21.1.77");
        t.file("run.bat", b"");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::NeoForge);
        assert_eq!(info.loader_version.as_deref(), Some("21.1.77"), "the newest of two");
        assert_eq!(info.minecraft_version.as_deref(), Some("1.21.1"));
        assert_eq!(crate::mccreate::neoforge_minecraft("21.0.167").as_deref(), Some("1.21"));
        assert_eq!(crate::mccreate::neoforge_minecraft("26.1.0.4").as_deref(), Some("26.1"));

        let old = Temp::new("neoforge-1201");
        old.dir("libraries/net/neoforged/forge/1.20.1-47.1.106");
        let info = detect(&old.0).unwrap();
        assert_eq!(info.loader, Loader::NeoForge);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.20.1"));
    }

    #[test]
    fn detects_paper_and_vanilla() {
        let t = Temp::new("paper");
        t.file("paper-1.21.4-15.jar", b"");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Paper);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.21.4"));
        assert_eq!(info.loader_version.as_deref(), Some("15"));
        assert!(!info.notes.iter().any(|n| n.contains("mods folder")), "Paper has no mods folder");

        let v = Temp::new("vanilla");
        v.jar("server.jar", &[("version.json", r#"{"id": "1.21.4"}"#)]);
        v.file("start.bat", b"");
        let info = detect(&v.0).unwrap();
        assert_eq!(info.loader, Loader::Vanilla);
        assert_eq!(info.minecraft_version.as_deref(), Some("1.21.4"));
        assert_eq!(info.launch, Some(Launch::Jar("server.jar".into())), "a known jar beats a script");
        assert_eq!(info.summary(), "Vanilla Minecraft 1.21.4");
    }

    #[test]
    fn unknown_server_with_only_a_script_still_has_a_launch() {
        let t = Temp::new("script-only");
        t.file("start.sh", b"");
        t.file("LaunchServer.bat", b"");
        t.file("server.properties", b"motd=hi\n");
        let info = detect(&t.0).unwrap();
        assert_eq!(info.loader, Loader::Unknown);
        assert!(info.looks_like_server());
        assert_eq!(info.launch, Some(Launch::Script("LaunchServer.bat".into())));
    }

    #[test]
    fn lists_mods_from_their_metadata() {
        let t = Temp::new("mods");
        t.jar("mods/sodium.jar", &[("fabric.mod.json", "\u{feff}{\"id\":\"sodium\",\"name\":\"Sodium\",\"version\":\"0.6.0\",\n\"description\":\"fast\nrendering\"}")]);
        t.jar(
            "mods/jei-1.20.1.jar",
            &[
                ("META-INF/mods.toml", "modLoader=\"javafml\"\n[[mods]]\nmodId=\"jei\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Just Enough Items\"\n"),
                ("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nImplementation-Version: 15.2.0.27\r\n"),
            ],
        );
        t.jar(
            "mods/ae2.jar.disabled",
            &[("META-INF/neoforge.mods.toml", "[[mods]]\nmodId='ae2'\nversion='19.0.1'\ndisplayName='Applied Energistics 2'\n")],
        );
        // Not valid TOML (Forge is lenient), and a multi-line description holding "version=".
        t.jar(
            "mods/odd.jar",
            &[("META-INF/mods.toml", "[[mods]]\nmodId=\"odd\"\ndescription='''\nversion=\"wrong\"\n'''\nversion=\"2.0\"\ndisplayName=\"Odd Mod\"\nbad line here = = =\n[[mods]]\nmodId=\"second\"\n")],
        );
        t.jar("mods/both.jar", &[("fabric.mod.json", r#"{"id":"both","version":"1.0"}"#), ("META-INF/mods.toml", "[[mods]]\nmodId=\"both\"\ndisplayName=\"Both Loaders\"\n")]);
        t.file("mods/not-a-zip.jar", b"hello");
        t.file("mods/readme.txt", b"");
        t.dir("mods/.removed");
        t.dir("mods/config.jar");

        let mods = list_mods(&t.0).unwrap();
        let names: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Applied Energistics 2", "Both Loaders", "Just Enough Items", "not-a-zip", "Odd Mod", "Sodium"]);

        let ae2 = &mods[0];
        assert!(!ae2.enabled);
        assert_eq!(ae2.file, "ae2.jar.disabled");
        assert_eq!(ae2.kinds, [ModKind::NeoForge]);
        assert_eq!(ae2.version.as_deref(), Some("19.0.1"));

        let both = &mods[1];
        assert_eq!(both.kinds, [ModKind::Fabric, ModKind::Forge]);
        assert_eq!(both.fits(Loader::Fabric), Some(true));
        assert_eq!(both.fits(Loader::Forge), Some(true));

        let jei = &mods[2];
        assert_eq!(jei.id.as_deref(), Some("jei"));
        assert_eq!(jei.version.as_deref(), Some("15.2.0.27"), "from the jar's manifest");
        assert_eq!(jei.fits(Loader::Fabric), Some(false));
        assert_eq!(jei.fits(Loader::NeoForge), Some(true));

        let plain = &mods[3];
        assert!(plain.kinds.is_empty() && plain.id.is_none());
        assert_eq!(plain.fits(Loader::Fabric), None);

        let odd = &mods[4];
        assert_eq!(odd.id.as_deref(), Some("odd"));
        assert_eq!(odd.version.as_deref(), Some("2.0"));

        let sodium = &mods[5];
        assert_eq!(sodium.version.as_deref(), Some("0.6.0"));
        assert_eq!(sodium.fits(Loader::Forge), Some(false));
        assert_eq!(sodium.fits(Loader::Paper), None);
        assert_eq!(count_enabled(&mods), (5, 1));

        assert!(list_mods(&t.0.join("nowhere")).unwrap().is_empty());
    }

    #[test]
    fn turns_mods_off_and_on_by_renaming() {
        let t = Temp::new("toggle");
        t.file("mods/a.jar", b"A");
        let new = set_mod_enabled(&t.0, "a.jar", false).unwrap();
        assert_eq!(new, "a.jar.disabled");
        assert!(!t.0.join("mods/a.jar").exists());
        assert_eq!(fs::read(t.0.join("mods/a.jar.disabled")).unwrap(), b"A");
        // Already off: nothing to do.
        assert_eq!(set_mod_enabled(&t.0, "a.jar.disabled", false).unwrap(), "a.jar.disabled");
        assert_eq!(set_mod_enabled(&t.0, "a.jar.disabled", true).unwrap(), "a.jar");
        assert_eq!(fs::read(t.0.join("mods/a.jar")).unwrap(), b"A");
    }

    #[test]
    fn never_replaces_a_file_when_toggling() {
        let t = Temp::new("clash");
        t.file("mods/a.jar", b"new");
        t.file("mods/a.jar.disabled", b"old");
        let err = set_mod_enabled(&t.0, "a.jar", false).unwrap_err();
        assert!(err.to_string().contains("already"));
        assert!(set_mod_enabled(&t.0, "a.jar.disabled", true).is_err());
        assert_eq!(fs::read(t.0.join("mods/a.jar")).unwrap(), b"new");
        assert_eq!(fs::read(t.0.join("mods/a.jar.disabled")).unwrap(), b"old");
    }

    #[test]
    fn refuses_names_that_leave_the_mods_folder() {
        let t = Temp::new("escape");
        t.file("mods/a.jar", b"");
        t.file("outside.jar", b"");
        for bad in ["../outside.jar", "..\\outside.jar", "sub/a.jar", "C:\\x.jar", "", "..", "a.txt", ".jar", "a.jar "] {
            assert!(set_mod_enabled(&t.0, bad, false).is_err(), "{bad:?}");
        }
        assert!(t.0.join("outside.jar").exists());
        assert!(set_mod_enabled(&t.0, "missing.jar", false).is_err());
        // No mods folder at all.
        let empty = Temp::new("escape-empty");
        assert!(set_mod_enabled(&empty.0, "a.jar", false).is_err());
    }

    #[test]
    fn sorts_versions_numerically() {
        let t = Temp::new("versions");
        t.dir("v/1.20.9");
        t.dir("v/1.20.10");
        t.dir("v/1.3");
        assert_eq!(only_child_dir(&t.0.join("v")).as_deref(), Some("1.20.10"));
    }

    #[test]
    fn edits_server_properties_in_place() {
        let text = "#Minecraft server properties\n#Sat Dec 20\nmotd=Old\nmax-players=20\npvp=true\n";
        let changes = vec![
            ("motd".to_owned(), "Igloo \u{a7}aGreen".to_owned()),
            ("pvp".to_owned(), "false".to_owned()),
            ("white-list".to_owned(), "true".to_owned()),
            ("level-seed".to_owned(), " C:\\x".to_owned()),
        ];
        let out = update_properties(text, &changes);
        assert_eq!(
            out,
            "#Minecraft server properties\n#Sat Dec 20\nmotd=Igloo \\u00A7aGreen\nmax-players=20\npvp=false\nwhite-list=true\nlevel-seed=\\ C:\\\\x\n"
        );
        // What it writes reads back the same.
        let p = Properties::parse(&out);
        for (k, v) in &changes {
            assert_eq!(p.get(k), Some(v.as_str()), "{k}");
        }
        assert_eq!(p.get("max-players"), Some("20"));
    }

    #[test]
    fn notices_a_server_running_elsewhere() {
        let t = Temp::new("lock");
        t.file("server.properties", b"level-name=my world\n");
        // No world yet, and the check makes none.
        assert!(!running_elsewhere(&t.0));
        assert!(!t.0.join("my world").exists());
        t.file("my world/session.lock", b"\xe2\x98\x83");
        assert!(!running_elsewhere(&t.0));
        let held = fs::OpenOptions::new().read(true).write(true).open(t.0.join("my world/session.lock")).unwrap();
        held.lock().unwrap();
        assert!(running_elsewhere(&t.0));
        drop(held);
        assert!(!running_elsewhere(&t.0));
        // Let go again, so a server can start, and left as it was.
        let after = fs::OpenOptions::new().read(true).write(true).open(t.0.join("my world/session.lock")).unwrap();
        assert!(after.try_lock().is_ok());
        // Windows refuses a read while it is locked.
        drop(after);
        assert_eq!(fs::read(t.0.join("my world/session.lock")).unwrap(), b"\xe2\x98\x83");
    }

    #[test]
    fn saves_server_properties_with_a_backup() {
        let t = Temp::new("props");
        t.file("server.properties", b"motd=A\n");
        save_properties(&t.0, &[("motd".into(), "B".into())]).unwrap();
        assert_eq!(fs::read_to_string(t.0.join("server.properties")).unwrap(), "motd=B\n");
        assert_eq!(fs::read_to_string(t.0.join("server.properties.banada-old")).unwrap(), "motd=A\n");
        let fresh = Temp::new("props-new");
        save_properties(&fresh.0, &[("motd".into(), "C".into())]).unwrap();
        assert_eq!(fs::read_to_string(fresh.0.join("server.properties")).unwrap(), "motd=C\n");
        assert!(!fresh.0.join("server.properties.banada-old").exists());
    }
}

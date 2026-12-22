//! The three-way link: the owner's Prism instance (where he changes and
//! tests mods), the Minecraft pack friends install, and the server's `mods`
//! folder. Prism is the source; changes flow from it to the other two.
//!
//! A [`Link`] (`<workspace>/prism-links/<pack>.json`) remembers which
//! instance a pack comes from, where each mod goes ([`Dest`]) and which
//! version of each mod the server got last. Mods are matched by mod id and
//! compared by content. What friends have is read from the published
//! manifest, so a publish that failed still shows as waiting.
//!
//! * [`link`] only records how things are now; nothing is copied.
//! * [`look`] compares all three and changes nothing.
//! * [`stage`] copies what will ship to a staging folder and checks every
//!   copy against what `look` saw, so a file that changes midway stops it.
//! * [`swap_server_mods`] changes the server's mods; [`Swapped::undo`] puts
//!   the old ones back if the server won't start.
//! * [`commit_pack`] swaps the staged files into the pack, ready to publish.
//! * [`back_up_world`] comes before the swap when mods leave the server.
//!
//! The server's pack is the linked pack whose link names the server's folder
//! ([`server_pack`]).
//!
//! The instance is only read, except by [`copy_config`], which the owner
//! asks for file by file, and `pack_details::fill_prism`, which writes the
//! pack's version and author.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use banada_core::{
    detect::prism::{self, cfg_value},
    manifest::{is_safe_id, Manifest, RelPath, Sha256},
    minecraft::{never_shipped, read_pack_file, MinecraftInfo, INSTANCE_CFG, INSTANCE_LOCATION, PACK_FILE},
};
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::{
    error::{AdminError, Result},
    mcbackup,
    mcserver::{self, ModInfo, ServerInfo, DISABLED_SUFFIX, MODS_FOLDER},
    mcsync, modconfig,
    minecraft::{clean_instance_cfg, pack_dir, put_in_place, real_dir, MINECRAFT_FOLDER},
    modrinth::set_aside,
    pack_details::{Chosen, Details},
    publish::{blob_path, load_existing, to_json, write_atomic},
    scan::{is_junk, is_link, read_pack_config, Experience, HashCache, PackConfig},
    workspace::Workspace,
};

/// The folder in the workspace that holds the links.
const LINKS_FOLDER: &str = "prism-links";
/// Files `copy_config` replaced in the instance are kept here first.
pub(crate) const BACKUPS_FOLDER: &str = "prism-backups";
/// Prism's list of what the owner unticked when exporting.
const PACKIGNORE: &str = ".packignore";
/// Folders in the game folder Prism itself leaves out of every export.
const PRISM_SKIPS: &[&str] = &["logs", "crash-reports", ".cache", ".fabric", ".quilt"];

fn invalid(text: impl Into<String>) -> AdminError {
    AdminError::Invalid(text.into())
}

// -------------------------------------------------------------------- Link ---

/// Where a mod goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dest {
    Both,
    Friends,
    Server,
    /// Stays in Prism.
    Nowhere,
}

/// Where a mod for players' games only, or for servers only, can go.
const CLIENT_DESTS: [Dest; 2] = [Dest::Friends, Dest::Nowhere];
const SERVER_DESTS: [Dest; 2] = [Dest::Server, Dest::Nowhere];

impl Dest {
    pub const ALL: [Dest; 4] = [Dest::Both, Dest::Friends, Dest::Server, Dest::Nowhere];

    pub fn friends(self) -> bool {
        matches!(self, Dest::Both | Dest::Friends)
    }

    pub fn server(self) -> bool {
        matches!(self, Dest::Both | Dest::Server)
    }

    /// The choices that make sense for a mod.
    fn choices(info: &ModInfo) -> &'static [Dest] {
        if info.client_only() {
            &CLIENT_DESTS
        } else if info.server_only() {
            &SERVER_DESTS
        } else {
            &Dest::ALL
        }
    }

    fn of(friends: bool, server: bool) -> Dest {
        match (friends, server) {
            (true, true) => Dest::Both,
            (true, false) => Dest::Friends,
            (false, true) => Dest::Server,
            (false, false) => Dest::Nowhere,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Dest::Both => "Friends + server",
            Dest::Friends => "Friends only",
            Dest::Server => "Server only",
            Dest::Nowhere => "Only me",
        }
    }
}

/// A mod jar as it was: its content, and whether it was turned on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub sha256: Sha256,
    pub enabled: bool,
}

/// One pack's link to a Prism instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// The instance folder (holds `instance.cfg`).
    pub instance: PathBuf,
    /// The server folder the server half was recorded for.
    #[serde(default)]
    pub server: Option<PathBuf>,
    /// Where each mod goes, by mod key.
    #[serde(default)]
    pub mods: BTreeMap<String, Dest>,
    /// What the server got from Prism last, by mod key.
    #[serde(default)]
    pub synced: BTreeMap<String, Version>,
    /// Files that ship although `.packignore` leaves them out.
    #[serde(default)]
    pub keep: BTreeSet<String>,
    /// The version and author in Prism when Banada last had the same (see
    /// `pack_details`). `None`: never compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

fn link_path(ws: &Workspace, pack_id: &str) -> PathBuf {
    ws.root.join(LINKS_FOLDER).join(format!("{pack_id}.json"))
}

/// Has this pack a link (without reading it)?
pub fn is_linked(ws: &Workspace, pack_id: &str) -> bool {
    link_path(ws, pack_id).is_file()
}

/// The pack's link, or `None` when it has none.
pub fn load_link(ws: &Workspace, pack_id: &str) -> Result<Option<Link>> {
    let path = link_path(ws, pack_id);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|source| AdminError::Json { what: path.display().to_string(), source }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AdminError::io(&path, e)),
    }
}

fn need_link(ws: &Workspace, pack_id: &str) -> Result<Link> {
    load_link(ws, pack_id)?.ok_or_else(|| invalid("This pack isn't linked to a Prism instance yet."))
}

pub fn save_link(ws: &Workspace, pack_id: &str, link: &Link) -> Result<()> {
    if !is_safe_id(pack_id) {
        return Err(invalid(format!("`{pack_id}` isn't a pack id")));
    }
    let path = link_path(ws, pack_id);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| AdminError::io(dir, e))?;
    }
    write_atomic(&path, &to_json(link))
}

/// Forget the link. The pack, the server and the instance stay as they are.
pub fn unlink(ws: &Workspace, pack_id: &str) -> Result<()> {
    let path = link_path(ws, pack_id);
    match fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(AdminError::io(&path, e)),
        _ => Ok(()),
    }
}

/// The same server folder? Windows paths don't mind capitals.
pub fn same_server(a: &Path, b: &Path) -> bool {
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| {
                let part = c.as_os_str().to_string_lossy();
                if cfg!(windows) { part.to_lowercase() } else { part.into_owned() }
            })
            .collect()
    };
    parts(a) == parts(b)
}

/// The pack that goes with this server: the linked pack whose link names it.
/// (Should two name it, the first by id.)
pub fn server_pack(ws: &Workspace, server: &Path) -> Option<String> {
    let mut ids: Vec<String> = fs::read_dir(ws.root.join(LINKS_FOLDER))
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_owned))
        // A deleted pack's link doesn't hold on to the server.
        .filter(|id| is_safe_id(id) && pack_dir(ws, id).is_dir())
        .collect();
    ids.sort();
    ids.into_iter().find(|id| {
        let link = load_link(ws, id).ok().flatten();
        link.and_then(|l| l.server).is_some_and(|s| same_server(&s, server))
    })
}

/// Does linking this pack include the server? Yes if it is this pack's
/// already, or no other pack's.
pub fn link_takes_server(ws: &Workspace, pack_id: &str, server: &Path) -> bool {
    let has = |id: &str| load_link(ws, id).ok().flatten().and_then(|l| l.server).is_some_and(|s| same_server(&s, server));
    has(pack_id) || server_pack(ws, server).is_none()
}

/// An instance the owner can link to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub folder: PathBuf,
    pub name: String,
    /// "Minecraft 1.21.1 · Fabric 0.16.5".
    pub summary: String,
}

/// Prism's instances on this PC (its own settings say where), without the
/// ones Banada installed.
pub fn instances() -> Vec<Instance> {
    let lookup = prism::Lookup::real();
    let data = prism::find(&lookup, None)
        .map(|p| p.data_dir)
        .or_else(|| lookup.data_dir_var.clone())
        .or_else(|| lookup.app_data.as_ref().map(|d| d.join("PrismLauncher")));
    data.map(|d| instances_in(&prism::instances_dir(&d))).unwrap_or_default()
}

/// The instances in one instances folder, by name.
pub fn instances_in(dir: &Path) -> Vec<Instance> {
    let mut found: Vec<Instance> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("banada-"))
        .filter_map(|e| {
            let folder = e.path();
            let info = read_pack_file(&fs::read(folder.join(PACK_FILE)).ok()?).ok()?;
            let name = instance_name(&folder).unwrap_or_else(|| e.file_name().to_string_lossy().into_owned());
            Some(Instance { folder, name, summary: info.summary() })
        })
        .collect();
    found.sort_by_key(|i| i.name.to_lowercase());
    found
}

fn instance_name(folder: &Path) -> Option<String> {
    let text = fs::read(folder.join(INSTANCE_CFG)).ok()?;
    cfg_value(&String::from_utf8_lossy(&text), "name").map(|n| n.trim().to_owned()).filter(|n| !n.is_empty())
}

/// `minecraft` or `.minecraft`, whichever the instance has.
fn game_folder(instance: &Path) -> Result<&'static str> {
    [".minecraft", "minecraft"]
        .into_iter()
        .find(|g| fs::symlink_metadata(instance.join(g)).is_ok_and(|m| m.is_dir() && !is_link(&m)))
        .ok_or_else(|| invalid(format!("{} has no Minecraft folder. Was the instance moved or deleted?", instance.display())))
}

// ------------------------------------------------------ Reading the instance ---

/// What `.packignore` leaves out.
struct Excludes {
    /// Lowercase paths; each covers everything below it.
    blocked: Vec<String>,
    keep: BTreeSet<String>,
}

impl Excludes {
    fn read(instance: &Path, keep: &BTreeSet<String>) -> Result<Excludes> {
        let path = instance.join(PACKIGNORE);
        let text = match fs::read(&path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(AdminError::io(&path, e)),
        };
        // `lines()` also drops a CR, which Prism itself doesn't: a file saved
        // with Windows line endings must still mean what it says.
        let blocked = text.lines().map(|l| l.trim_end_matches('/').to_lowercase()).filter(|l| !l.trim().is_empty()).collect();
        Ok(Excludes { blocked, keep: keep.iter().map(|k| k.to_lowercase()).collect() })
    }

    /// Is this path left out by the owner's list (and not kept on purpose)?
    fn blocks(&self, rel: &str) -> bool {
        let rel = rel.to_lowercase();
        let covered = |b: &String| rel == *b || rel.strip_prefix(b.as_str()).is_some_and(|r| r.starts_with('/'));
        !self.keep.contains(&rel) && self.blocked.iter().any(covered)
    }
}

/// Never part of a pack from Prism, whatever `.packignore` says: each
/// player's own things, caches, and folders of old mods.
fn never(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let mut parts = lower.split('/');
    if !matches!(parts.next(), Some("minecraft" | ".minecraft")) {
        return lower == PACKIGNORE;
    }
    let first = parts.next().unwrap_or_default();
    let in_folder = parts.next().is_some();
    // Faces of players seen online: new ones turn up all the time.
    let skins = lower.split_once('/').is_some_and(|(_, r)| r.starts_with("assets/skins/"));
    skins || never_shipped(rel) || (in_folder && (PRISM_SKIPS.contains(&first) || first.starts_with("mods-backup")))
}

/// One file of the instance.
#[derive(Clone, Debug)]
struct Source {
    path: PathBuf,
    size: u64,
    sha256: Sha256,
}

/// The instance's files, sorted into what may ship and what `.packignore` leaves out.
struct Reading {
    files: BTreeMap<String, Source>,
    blocked: BTreeSet<String>,
}

fn walk(instance: &Path, rel: &str, excludes: &Excludes, cache: &HashCache, out: &mut Reading) -> Result<()> {
    let dir = instance.join(rel);
    for entry in fs::read_dir(&dir).map_err(|e| AdminError::io(&dir, e))? {
        let entry = entry.map_err(|e| AdminError::io(&dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let path = entry.path();
        // A file that vanished since the folder was listed is simply gone.
        let Ok(md) = fs::symlink_metadata(&path) else { continue };
        if is_link(&md) || is_junk(&name) {
            continue;
        }
        if md.is_dir() {
            // Asked about a file inside: worlds and caches (gigabytes) aren't even listed.
            if !never(&format!("{child}/x")) {
                walk(instance, &child, excludes, cache, out)?;
            }
            continue;
        }
        if never(&child) || RelPath::new(child.as_str()).is_err() {
            continue;
        }
        if excludes.blocks(&child) {
            out.blocked.insert(child.to_lowercase());
            continue;
        }
        let sha256 = cache.hash(&path, &md)?;
        out.files.insert(child, Source { path, size: md.len(), sha256 });
    }
    Ok(())
}

// -------------------------------------------------------------------- Mods ---

/// A mod jar in one of the three places.
#[derive(Clone, Debug)]
struct Jar {
    info: ModInfo,
    path: PathBuf,
    version: Version,
}

/// How a mod is recognised in all three places: its id, or its file name
/// when the jar doesn't say one.
fn key_of(info: &ModInfo) -> String {
    match &info.id {
        Some(id) => format!("id:{}", id.to_lowercase()),
        None => file_key(&info.file),
    }
}

fn file_key(file: &str) -> String {
    format!("file:{}", plain_name(file))
}

/// The lowercase file name without `.disabled`.
fn plain_name(file: &str) -> String {
    let lower = file.to_lowercase();
    lower.strip_suffix(DISABLED_SUFFIX).unwrap_or(&lower).to_owned()
}

/// Jars by key. When two jars share an id (an old version left behind), the
/// first turned-on one has it and the rest go by file name.
fn by_key(mut jars: Vec<Jar>) -> BTreeMap<String, Jar> {
    jars.sort_by_key(|j| (!j.info.enabled, j.info.file.to_lowercase()));
    let mut out = BTreeMap::new();
    for jar in jars {
        let key = key_of(&jar.info);
        let key = if out.contains_key(&key) { file_key(&jar.info.file) } else { key };
        out.insert(key, jar);
    }
    out
}

fn jars_in(dir: &Path, cache: &HashCache) -> Result<BTreeMap<String, Jar>> {
    let mut jars = Vec::new();
    for info in mcserver::list_mods_in(dir)? {
        let path = dir.join(&info.file);
        let md = fs::symlink_metadata(&path).map_err(|e| AdminError::io(&path, e))?;
        let sha256 = cache.hash(&path, &md)?;
        jars.push(Jar { version: Version { sha256, enabled: info.enabled }, info, path });
    }
    Ok(by_key(jars))
}

/// The jar's name when `rel` is a mod directly in the mods folder.
fn mod_file<'a>(game: &str, rel: &'a str) -> Option<&'a str> {
    let mut parts = rel.split('/');
    let (g, m, file) = (parts.next()?, parts.next()?, parts.next()?);
    let in_mods = g.eq_ignore_ascii_case(game) && m.eq_ignore_ascii_case(MODS_FOLDER) && parts.next().is_none();
    (in_mods && plain_name(file).ends_with(".jar")).then_some(file)
}

/// The mods friends have now, from the published manifest. The jars are read
/// from the site itself, so their ids are known even when the pack moved on.
fn published_mods(site: &Path, manifest: &Manifest, game: &str) -> BTreeMap<String, Jar> {
    let jars = manifest
        .files
        .iter()
        .filter_map(|f| {
            let file = mod_file(game, f.path.as_str())?;
            let path = blob_path(site, &f.sha256);
            let info = mcserver::read_mod_as(&path, file)?;
            Some(Jar { version: Version { sha256: f.sha256, enabled: info.enabled }, info, path })
        })
        .collect();
    by_key(jars)
}

// ----------------------------------------------------------------- Linking ---

/// Link a pack to an instance: record how things are now, copy nothing.
/// Mods the server has too are kept in step from here on; every other mod
/// goes to friends only, or nowhere if `.packignore` leaves it out.
/// `server` is the server folder this pack is for, if any.
pub fn link(ws: &Workspace, pack_id: &str, instance: &Path, server: Option<&Path>, cache: &HashCache) -> Result<Link> {
    let pack_file = instance.join(PACK_FILE);
    let bytes = fs::read(&pack_file).map_err(|e| AdminError::io(&pack_file, e))?;
    read_pack_file(&bytes).map_err(|why| invalid(format!("That isn't a Prism instance: {why}.")))?;
    // Linking again (another server, say) keeps what the owner chose to ship.
    let old = load_link(ws, pack_id).ok().flatten();
    let (version, author) = old.iter().find(|l| l.instance == instance).map(|l| (l.version.clone(), l.author.clone())).unwrap_or_default();
    let keep = old.map(|l| l.keep).unwrap_or_default();
    let game = game_folder(instance)?;
    let excludes = Excludes::read(instance, &keep)?;
    let ours = jars_in(&instance.join(game).join(MODS_FOLDER), cache)?;
    let theirs = match server {
        Some(s) => jars_in(&s.join(MODS_FOLDER), cache)?,
        None => BTreeMap::new(),
    };
    let mut link = Link {
        instance: instance.to_path_buf(),
        server: server.map(Path::to_path_buf),
        mods: BTreeMap::new(),
        synced: BTreeMap::new(),
        keep,
        version,
        author,
    };
    for (key, jar) in &ours {
        let friends = !excludes.blocks(&format!("{game}/{MODS_FOLDER}/{}", jar.info.file));
        let on_server = theirs.contains_key(key) && !jar.info.client_only();
        link.mods.insert(key.clone(), Dest::of(friends, on_server));
        if on_server {
            link.synced.insert(key.clone(), jar.version);
        }
    }
    save_link(ws, pack_id, &link)?;
    Ok(link)
}

/// Where a mod never seen before goes until the owner says otherwise.
fn default_dest(info: &ModInfo, blocked: bool, has_server: bool) -> Dest {
    Dest::of(!blocked && !info.server_only(), has_server && !blocked && !info.client_only())
}

// ----------------------------------------------------------------- Looking ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Added,
    Updated,
    Removed,
    TurnedOn,
    TurnedOff,
}

/// A mod that friends or the server don't have as Prism does.
#[derive(Clone, Debug)]
pub struct ModChange {
    pub key: String,
    pub name: String,
    /// The version friends or the server have now.
    pub old: Option<String>,
    pub new: Option<String>,
    pub change: Change,
    pub dest: Dest,
    /// Will change for friends / on the server.
    pub friends: bool,
    pub server: bool,
    /// The server's jar is on and the new one is turned off (also when its
    /// content changed, so `change` says "updated").
    pub server_off: bool,
    /// Where it can go.
    pub options: &'static [Dest],
}

/// A mod someone changed on the server itself since the last sync. Left
/// alone until the owner asks for Prism's.
#[derive(Clone, Debug)]
pub struct Drift {
    pub key: String,
    pub name: String,
    pub prism: String,
    /// The server's version; `None` when it isn't there any more.
    pub server: Option<String>,
}

/// A mod in Prism and where it goes, for the full list.
#[derive(Clone, Debug)]
pub struct ModChoice {
    pub key: String,
    pub name: String,
    pub dest: Dest,
    /// Prism's version of it.
    pub version: Option<String>,
    /// Where it can go.
    pub options: &'static [Dest],
}

#[derive(Clone, Debug)]
struct Put {
    file: String,
    source: Source,
}

/// How Prism, friends and the server compare.
#[derive(Clone, Debug)]
pub struct Look {
    pub instance_name: String,
    pub info: MinecraftInfo,
    pub mods: Vec<ModChange>,
    pub drift: Vec<Drift>,
    pub choices: Vec<ModChoice>,
    /// How many mods are turned on in the server's folder.
    pub server_mods: usize,
    /// Other files that change for friends: settings, resource packs, shaders...
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    /// Friends have these, but `.packignore` leaves them out: they will stop shipping.
    pub stops: Vec<String>,
    /// Why the server's mods can't be changed now, if so.
    pub server_blocked: Option<String>,
    /// Mods the server has and friends should, whose published version is
    /// another or missing: friends may not be able to join.
    pub behind: Vec<String>,
    /// Settings files in both Prism and the server that say different things.
    pub settings_differ: Vec<String>,
    /// Minecraft has the instance open.
    pub game_open: bool,
    /// The pack's version and author.
    pub details: Details,
    link: Link,
    server: Option<PathBuf>,
    ship: BTreeMap<String, Source>,
    cfg: Vec<u8>,
    put: Vec<Put>,
    take: Vec<String>,
    /// What the server will have from Prism once `put` and `take` are done.
    synced_after: BTreeMap<String, Version>,
}

impl Look {
    pub fn for_server(&self) -> bool {
        !self.put.is_empty() || !self.take.is_empty()
    }

    pub fn for_friends(&self) -> bool {
        self.mods.iter().any(|m| m.friends) || self.other_files() > 0 || self.details.changed
    }

    pub fn other_files(&self) -> usize {
        self.added.len() + self.changed.len() + self.removed.len() + self.stops.len()
    }

    /// The server folder the link was made for.
    pub fn linked_server(&self) -> Option<&Path> {
        self.link.server.as_deref()
    }

    pub fn in_step(&self) -> bool {
        !self.for_server() && !self.for_friends()
    }

    /// Mods that will be gone from the server (their blocks and items go too).
    pub fn leaves_server(&self) -> impl Iterator<Item = &ModChange> {
        self.mods.iter().filter(|m| m.server && (m.server_off || matches!(m.change, Change::Removed | Change::TurnedOff)))
    }

    /// "Prism is 2 mods and 3 other files ahead of friends and the server."
    pub fn summary(&self) -> String {
        if self.in_step() {
            return "Everyone has what's in Prism.".into();
        }
        let count = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let mut what = Vec::new();
        if !self.mods.is_empty() {
            what.push(count(self.mods.len(), "mod"));
        }
        if self.other_files() > 0 {
            what.push(count(self.other_files(), if self.mods.is_empty() { "file" } else { "other file" }));
        }
        if what.is_empty() {
            return "The pack has a new version number or author for friends.".into();
        }
        let who = match (self.for_friends(), self.for_server()) {
            (true, true) => "friends and the server",
            (false, true) => "the server",
            _ => "friends",
        };
        format!("Prism is {} ahead of {who}.", what.join(" and "))
    }
}

/// `instance.cfg` without its `[UI]` part: how wide the owner's columns are
/// in Prism's windows. It changes all the time and is nobody else's business.
fn without_ui(text: &str) -> String {
    let mut keep = true;
    let mut out = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            keep = !line.trim().eq_ignore_ascii_case("[UI]");
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_end().to_owned() + "\n"
}

fn describe(info: &ModInfo) -> String {
    let version = info.version.clone().unwrap_or_else(|| info.file.clone());
    if info.enabled { version } else { format!("{version} (turned off)") }
}

/// The jar one of Prism's `.pw.toml` notes is about (`filename = 'x.jar'`).
fn noted_jar(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    toml::from_str::<toml::Table>(&text).ok()?.get("filename")?.as_str().map(plain_name)
}

fn pack_config(folder: &Path) -> Result<PackConfig> {
    if real_dir(folder)? { read_pack_config(folder) } else { Ok(PackConfig::default()) }
}

/// Bigger settings files aren't compared.
const COMPARE_MAX: u64 = 1024 * 1024;

/// The lines that say something: no blank ones, no comments.
fn meaningful(bytes: &[u8]) -> Vec<&[u8]> {
    bytes
        .split(|b| *b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .filter(|l| {
            let text = l.trim_ascii_start();
            !text.is_empty() && !text.starts_with(b"#") && !text.starts_with(b"//")
        })
        .collect()
}

/// A settings file small enough to compare.
fn settings_file(path: &Path) -> Option<Vec<u8>> {
    let md = fs::symlink_metadata(path).ok()?;
    if !md.is_file() || md.len() > COMPARE_MAX {
        return None;
    }
    fs::read(path).ok()
}

fn compare_settings(game: &Path, server: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(server.join(rel)) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let child = format!("{rel}/{name}");
        let Ok(md) = fs::symlink_metadata(entry.path()) else { continue };
        if is_link(&md) || is_junk(&name) {
            continue;
        }
        if md.is_dir() {
            compare_settings(game, server, &child, out);
        } else if let (Some(prisms), Some(theirs)) = (settings_file(&game.join(&child)), settings_file(&entry.path())) {
            if meaningful(&prisms) != meaningful(&theirs) {
                out.push(child);
            }
        }
    }
}

/// Compare Prism with what friends and the server have. Changes nothing but
/// the link's own notes. `server` is the server this pack is for, if any.
pub fn look(ws: &Workspace, pack_id: &str, server: Option<&ServerInfo>, cache: &HashCache) -> Result<Look> {
    let mut link = need_link(ws, pack_id)?;
    let before = link.clone();
    let instance = link.instance.clone();
    let game = game_folder(&instance)?;
    let excludes = Excludes::read(&instance, &link.keep)?;
    let mut reading = Reading { files: BTreeMap::new(), blocked: BTreeSet::new() };
    walk(&instance, "", &excludes, cache, &mut reading)?;
    let pack_file = instance.join(PACK_FILE);
    let bytes = fs::read(&pack_file).map_err(|e| AdminError::io(&pack_file, e))?;
    let info = read_pack_file(&bytes).map_err(invalid)?;
    let mods_dir = instance.join(game).join(MODS_FOLDER);
    let ours = jars_in(&mods_dir, cache)?;
    let site = ws.site();
    let manifest = load_existing(&site, pack_id)?;
    let published = manifest.as_ref().map(|m| published_mods(&site, m, game)).unwrap_or_default();

    // The server half: only for the server this link was made for.
    let server_blocked = server.and_then(|s| {
        if !link.server.as_deref().is_some_and(|l| same_server(l, &s.folder)) {
            return Some("This pack was linked without the server you have now. Link it again to include the server.".to_owned());
        }
        let mismatch = mcsync::version_mismatches(&info, s).into_iter().next()?;
        Some(format!("{mismatch} The server's mods stay as they are until both match."))
    });
    // What the server has is read even when its mods can't be changed now.
    let linked = server.filter(|s| link.server.as_deref().is_some_and(|l| same_server(l, &s.folder)));
    let server_jars = match linked {
        Some(s) => jars_in(&s.folder.join(MODS_FOLDER), cache)?,
        None => BTreeMap::new(),
    };
    let mut settings_differ = Vec::new();
    if let Some(s) = linked {
        for root in ["config", "defaultconfigs"] {
            compare_settings(&instance.join(game), &s.folder, root, &mut settings_differ);
        }
        settings_differ.sort_by_key(|p| p.to_lowercase());
    }
    let server = server.filter(|_| server_blocked.is_none());
    let none = BTreeMap::new();
    let theirs = if server.is_some() { &server_jars } else { &none };
    let mut behind = Vec::new();

    // Mods, one by one.
    let mut ship = reading.files;
    let mut mods = Vec::new();
    let mut drift = Vec::new();
    let mut choices = Vec::new();
    let (mut put, mut take) = (Vec::new(), Vec::new());
    let mut synced_after = link.synced.clone();
    // Jars that don't go to friends; Prism's notes about them don't either.
    let mut staying = BTreeSet::new();
    for (key, jar) in &ours {
        let rel = format!("{game}/{MODS_FOLDER}/{}", jar.info.file);
        let blocked = excludes.blocks(&rel);
        let has_server = link.server.is_some();
        let chosen = link.mods.entry(key.clone()).or_insert_with(|| default_dest(&jar.info, blocked, has_server));
        // A mod for players' games only never goes to the server. A link made
        // before says it did: forget that, and leave the server's copy be.
        // One set to "Server only" stays with friends who have it already.
        if jar.info.client_only() {
            let friends = chosen.friends() || (*chosen == Dest::Server && published.contains_key(key));
            *chosen = Dest::of(friends, false);
            link.synced.remove(key);
            synced_after.remove(key);
        }
        let mut dest = *chosen;
        // `.packignore` has the last word on what friends get.
        if blocked && dest.friends() {
            dest = Dest::of(false, dest.server());
        }
        let options = Dest::choices(&jar.info);
        choices.push(ModChoice { key: key.clone(), name: jar.info.name.clone(), dest, version: jar.info.version.clone(), options });
        if !dest.friends() {
            ship.remove(&rel);
            staying.insert(plain_name(&jar.info.file));
        }
        let old_friends = published.get(key);
        let old_server = theirs.get(key);
        if manifest.is_some() && dest == Dest::Both && !jar.info.client_only() {
            let there = server_jars.get(key).filter(|s| s.info.enabled);
            if there.is_some_and(|s| old_friends.map(|o| o.version) != Some(s.version)) {
                behind.push(jar.info.name.clone());
            }
        }
        let friends = match old_friends {
            Some(old) => !dest.friends() || old.version != jar.version || !old.info.file.eq_ignore_ascii_case(&jar.info.file),
            None => dest.friends(),
        };
        let mut on_server = false;
        if server.is_some() && dest.server() {
            if old_server.is_some_and(|s| s.version == jar.version) {
                link.synced.insert(key.clone(), jar.version);
                synced_after.insert(key.clone(), jar.version);
            } else if link.synced.get(key) == Some(&jar.version) {
                // Prism didn't change since the last sync, so the server did.
                drift.push(Drift {
                    key: key.clone(),
                    name: jar.info.name.clone(),
                    prism: describe(&jar.info),
                    server: old_server.map(|s| describe(&s.info)),
                });
            } else {
                on_server = true;
                if let Some(old) = old_server {
                    take.push(old.info.file.clone());
                }
                let source = Source { path: jar.path.clone(), size: jar.info.size, sha256: jar.version.sha256 };
                put.push(Put { file: jar.info.file.clone(), source });
                synced_after.insert(key.clone(), jar.version);
            }
        }
        if !friends && !on_server {
            continue;
        }
        let old = old_server.filter(|_| on_server).or(old_friends);
        let change = match old {
            _ if !dest.friends() && !on_server => Change::Removed,
            None => Change::Added,
            Some(o) if o.version.sha256 == jar.version.sha256 && o.version.enabled != jar.version.enabled => {
                if jar.version.enabled { Change::TurnedOn } else { Change::TurnedOff }
            }
            Some(_) => Change::Updated,
        };
        mods.push(ModChange {
            key: key.clone(),
            name: jar.info.name.clone(),
            old: old.and_then(|o| o.info.version.clone()),
            new: jar.info.version.clone().filter(|_| change != Change::Removed),
            change,
            dest,
            friends,
            server: on_server,
            server_off: on_server && !jar.info.enabled && old_server.is_some_and(|s| s.info.enabled),
            options,
        });
    }

    // Mods that are gone from Prism: from friends, and from the server only
    // if it got them from Prism. Anything else on the server is its own.
    let gone: BTreeSet<&String> = published.keys().chain(before.synced.keys()).filter(|k| !ours.contains_key(*k)).collect();
    for key in gone {
        let old_friends = published.get(key);
        let old_server = theirs.get(key).filter(|_| before.synced.contains_key(key));
        if server.is_some() {
            synced_after.remove(key);
            if old_server.is_none() {
                link.synced.remove(key);
            }
        }
        if let Some(old) = old_server {
            take.push(old.info.file.clone());
        }
        let Some(old) = old_server.or(old_friends) else { continue };
        mods.push(ModChange {
            key: key.clone(),
            name: old.info.name.clone(),
            old: old.info.version.clone(),
            new: None,
            change: Change::Removed,
            dest: Dest::of(old_friends.is_some(), old_server.is_some()),
            friends: old_friends.is_some(),
            server: old_server.is_some(),
            server_off: false,
            options: &Dest::ALL,
        });
    }
    link.mods.retain(|key, _| ours.contains_key(key) || published.contains_key(key) || before.synced.contains_key(key));
    mods.sort_by_key(|m| m.name.to_lowercase());
    choices.sort_by_key(|m| m.name.to_lowercase());
    drift.sort_by_key(|m| m.name.to_lowercase());
    behind.sort_by_key(|m| m.to_lowercase());

    // Two mods can't end up as one file on the server.
    let mut names = BTreeSet::new();
    if let Some(twice) = put.iter().find(|p| !names.insert(p.file.to_lowercase())) {
        return Err(invalid(format!("Two mods in Prism are both called {}. Remove one of them.", twice.file)));
    }

    // Prism's notes about a mod (mods/.index/x.pw.toml) go where the mod goes.
    let index = format!("{game}/{MODS_FOLDER}/.index/");
    let is_note = |rel: &str| rel.to_ascii_lowercase().starts_with(&index);
    ship.retain(|rel, source| !is_note(rel) || noted_jar(&source.path).is_none_or(|jar| !staying.contains(&jar)));

    // instance.cfg, cleaned for friends. If only Prism's window layout
    // differs from what the pack has, the pack's stays.
    let folder = pack_dir(ws, pack_id);
    let config = pack_config(&folder)?;
    let name = config.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| pack_id.to_owned());
    let cfg_path = instance.join(INSTANCE_CFG);
    let text = fs::read(&cfg_path).map_err(|e| AdminError::io(&cfg_path, e))?;
    let text = String::from_utf8_lossy(&text);
    let details = Details::compare(&link, &config, manifest.as_ref(), &text);
    details.note_same(&mut link);
    let mut cfg = without_ui(&clean_instance_cfg(&text, &name)).into_bytes();
    if let Ok(old) = fs::read(folder.join(INSTANCE_LOCATION).join(INSTANCE_CFG)) {
        if without_ui(&String::from_utf8_lossy(&old)).as_bytes() == cfg {
            cfg = old;
        }
    }

    // Every other file, against what is published. (Mods were compared
    // above, and Prism's notes about them aren't worth mentioning.)
    let live: BTreeMap<String, (&str, Sha256)> = manifest
        .iter()
        .flat_map(|m| &m.files)
        .filter(|f| f.location.eq_ignore_ascii_case(INSTANCE_LOCATION))
        .map(|f| (f.path.as_str().to_lowercase(), (f.path.as_str(), f.sha256)))
        .collect();
    let counts = |rel: &str| mod_file(game, rel).is_none() && !is_note(rel);
    let (mut added, mut changed, mut removed, mut stops) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (rel, source) in ship.iter().filter(|(rel, _)| counts(rel)) {
        let sha = if rel.eq_ignore_ascii_case(INSTANCE_CFG) { Sha256::of_bytes(&cfg) } else { source.sha256 };
        match live.get(&rel.to_lowercase()) {
            None => added.push(rel.clone()),
            Some((_, old)) if *old != sha => changed.push(rel.clone()),
            Some(_) => {}
        }
    }
    let ships: BTreeSet<String> = ship.keys().map(|r| r.to_lowercase()).collect();
    for (lower, (rel, _)) in &live {
        if !counts(rel) || ships.contains(lower) {
            continue;
        }
        let list = if reading.blocked.contains(lower) { &mut stops } else { &mut removed };
        list.push((*rel).to_owned());
    }

    if link != before {
        save_link(ws, pack_id, &link)?;
    }
    Ok(Look {
        instance_name: instance_name(&instance).unwrap_or_else(|| "your Prism instance".into()),
        info,
        mods,
        drift,
        choices,
        server_mods: server_jars.values().filter(|j| j.info.enabled).count(),
        added,
        changed,
        removed,
        stops,
        server_blocked,
        behind,
        settings_differ,
        game_open: game_open(&mods_dir),
        details,
        server: server.map(|s| s.folder.clone()),
        link,
        ship,
        cfg,
        put,
        take,
        synced_after,
    })
}

// ----------------------------------------------------------------- Choices ---

/// Change where a mod goes. Sending one that `.packignore` leaves out to
/// friends keeps it shipping from now on. Taking the server off the list
/// makes the server's copy its own: it stays there.
pub fn set_dest(ws: &Workspace, pack_id: &str, key: &str, dest: Dest) -> Result<()> {
    let mut link = need_link(ws, pack_id)?;
    let was = link.mods.insert(key.to_owned(), dest);
    if was.is_none_or(|w| w.server() != dest.server()) {
        // With nothing recorded, the next look offers it to the server.
        link.synced.remove(key);
    }
    let game = game_folder(&link.instance)?;
    let dir = link.instance.join(game).join(MODS_FOLDER);
    let found = mcserver::list_mods_in(&dir)?.into_iter().find(|m| key_of(m) == key || file_key(&m.file) == key);
    if let Some(info) = found {
        let rel = format!("{game}/{MODS_FOLDER}/{}", info.file);
        if !dest.friends() {
            link.keep.remove(&rel);
        } else if Excludes::read(&link.instance, &link.keep)?.blocks(&rel) {
            link.keep.insert(rel);
        }
    }
    save_link(ws, pack_id, &link)
}

/// Keep shipping files although `.packignore` leaves them out.
pub fn keep_shipping(ws: &Workspace, pack_id: &str, files: &[String]) -> Result<()> {
    let mut link = need_link(ws, pack_id)?;
    link.keep.extend(files.iter().cloned());
    save_link(ws, pack_id, &link)
}

/// Offer Prism's version of a mod that was changed on the server.
pub fn use_prisms(ws: &Workspace, pack_id: &str, key: &str) -> Result<()> {
    let mut link = need_link(ws, pack_id)?;
    // A version Prism never had: the next look sees a difference and offers
    // Prism's, and the mod still counts as one that came from Prism.
    link.synced.insert(key.to_owned(), Version { sha256: Sha256::of_bytes(b""), enabled: true });
    save_link(ws, pack_id, &link)
}

// ----------------------------------------------------------------- Staging ---

/// Copies of everything that will change, checked against the look.
#[derive(Debug)]
pub struct Staged {
    pack_id: String,
    dir: PathBuf,
}

impl Staged {
    fn instance(&self) -> PathBuf {
        self.dir.join(INSTANCE_LOCATION)
    }

    fn server_mods(&self) -> PathBuf {
        self.dir.join("server-mods")
    }

    /// Throw the copies away.
    pub fn discard(&self) {
        let _ = fs::remove_dir_all(&self.dir);
        if let Some(root) = self.dir.parent() {
            let _ = fs::remove_dir(root); // only if empty
        }
    }
}

/// Copy `source` and check the copy is exactly what the look saw.
fn copy_checked(source: &Source, dest: &Path) -> Result<()> {
    let changed = || {
        let name = source.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        invalid(format!("{name} changed in Prism while it was being copied, so nothing was updated. Check again, then update."))
    };
    let from = match File::open(&source.path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(changed()),
        Err(e) => return Err(AdminError::io(&source.path, e)),
    };
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| AdminError::io(parent, e))?;
    }
    let mut to = File::create(dest).map_err(|e| AdminError::io(dest, e))?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    // One byte more than expected is enough to notice it grew.
    let mut from = from.take(source.size + 1);
    loop {
        let n = from.read(&mut buf).map_err(|e| AdminError::io(&source.path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        to.write_all(&buf[..n]).map_err(|e| AdminError::io(dest, e))?;
    }
    to.flush().map_err(|e| AdminError::io(dest, e))?;
    if Sha256::from_bytes(hasher.finalize().into()) != source.sha256 {
        return Err(changed());
    }
    Ok(())
}

/// Copy what will ship, and the server's new jars, into a staging folder.
/// The pack, the server and the site aren't touched.
pub fn stage(ws: &Workspace, pack_id: &str, look: &Look, progress: &dyn Fn(usize, usize)) -> Result<Staged> {
    let staged = Staged { pack_id: pack_id.to_owned(), dir: ws.root.join("import-staging").join(pack_id) };
    if real_dir(&staged.dir)? {
        fs::remove_dir_all(&staged.dir).map_err(|e| AdminError::io(&staged.dir, e))?;
    }
    let run = || -> Result<()> {
        let total = look.put.len() + if look.for_friends() { look.ship.len() } else { 0 };
        for (n, put) in look.put.iter().enumerate() {
            copy_checked(&put.source, &staged.server_mods().join(&put.file))?;
            progress(n + 1, total);
        }
        if !look.for_friends() {
            return Ok(());
        }
        let instance = staged.instance();
        fs::create_dir_all(&instance).map_err(|e| AdminError::io(&instance, e))?;
        for (n, (rel, source)) in look.ship.iter().enumerate() {
            let dest = rel.split('/').fold(instance.clone(), |p, c| p.join(c));
            if rel.eq_ignore_ascii_case(INSTANCE_CFG) {
                fs::write(&dest, &look.cfg).map_err(|e| AdminError::io(&dest, e))?;
            } else {
                copy_checked(source, &dest)?;
            }
            progress(look.put.len() + n + 1, total);
        }
        Ok(())
    };
    match run() {
        Ok(()) => Ok(staged),
        Err(e) => {
            staged.discard();
            Err(e)
        }
    }
}

// ------------------------------------------------------------------ Server ---

/// What was done to the server's mods, so it can be undone.
#[derive(Debug, Default)]
pub struct Swapped {
    /// (where it was, where it is now)
    aside: Vec<(PathBuf, PathBuf)>,
    added: Vec<PathBuf>,
}

impl Swapped {
    /// Take the new jars out and put the old ones back.
    pub fn undo(self) -> Result<()> {
        let mut problems = Vec::new();
        for path in self.added {
            if let Err(e) = fs::remove_file(&path) {
                problems.push(format!("couldn't remove {}: {e}", path.display()));
            }
        }
        for (was, now) in self.aside {
            // Never over a file that is there now.
            if fs::symlink_metadata(&was).is_ok() {
                problems.push(format!("{} is still there, so the old one stays in {}", was.display(), now.display()));
            } else if let Err(e) = fs::rename(&now, &was) {
                problems.push(format!("couldn't put {} back from {}: {e}", was.display(), now.display()));
            } else if let Some(dir) = now.parent() {
                let _ = fs::remove_dir(dir); // only once it's empty
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(invalid(format!("The server's old mods couldn't all be put back: {}.", problems.join("; "))))
        }
    }
}

/// Put the staged jars on the server. The jars they replace, and those that
/// are gone from Prism, move to `mods/.removed/<stamp>/`. If anything fails,
/// everything is put back. The server must be stopped.
pub fn swap_server_mods(look: &Look, staged: &Staged, stamp: &str) -> Result<Swapped> {
    let Some(server) = &look.server else { return Ok(Swapped::default()) };
    let mods = server.join(MODS_FOLDER);
    let mut swapped = Swapped::default();
    let run = |swapped: &mut Swapped| -> Result<()> {
        fs::create_dir_all(&mods).map_err(|e| AdminError::io(&mods, e))?;
        for file in &look.take {
            let aside = set_aside(server, file, stamp)?;
            swapped.aside.push((mods.join(file), aside));
        }
        for put in &look.put {
            let to = mods.join(&put.file);
            if fs::symlink_metadata(&to).is_ok() {
                return Err(invalid(format!("{} is already in the server's mods folder", put.file)));
            }
            let from = staged.server_mods().join(&put.file);
            let tmp = mods.join(format!("{}.banada-copy", put.file));
            let copied = fs::copy(&from, &tmp).and_then(|_| fs::rename(&tmp, &to));
            if let Err(e) = copied {
                let _ = fs::remove_file(&tmp);
                return Err(AdminError::io(&to, e));
            }
            swapped.added.push(to);
        }
        Ok(())
    };
    match run(&mut swapped) {
        Ok(()) => Ok(swapped),
        Err(e) => match swapped.undo() {
            Ok(()) => Err(e),
            Err(worse) => Err(invalid(format!("{e}. {worse}"))),
        },
    }
}

/// A full backup of the server's world, for before mods leave the server (their
/// blocks and items go with them). `None` when there is no world yet. `free`
/// is the drive's free space, if known. The server must be stopped.
pub fn back_up_world(server: &Path, stamp: &str, free: Option<u64>, progress: &mut dyn FnMut(&str)) -> Result<Option<PathBuf>> {
    let level = mcserver::level_name(server).map_err(|e| AdminError::io(&server.join("server.properties"), e))?;
    let world = server.join(&level);
    match fs::symlink_metadata(&world) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(AdminError::io(&world, e)),
        Ok(md) if !md.is_dir() || is_link(&md) => {
            return Err(invalid(format!("{} is a link or a file, so it can't be backed up here", world.display())));
        }
        Ok(_) => {}
    }
    mcbackup::check_room(server, &level, free).map_err(|e| invalid(e.to_string()))?;
    // Not an "-auto" one: the schedule never deletes it.
    mcbackup::backup(server, &level, stamp, false, progress).map(Some).map_err(|e| invalid(e.to_string()))
}

/// The server runs with its new mods: remember what it got.
pub fn server_done(ws: &Workspace, pack_id: &str, look: &Look) -> Result<()> {
    if look.server.is_none() {
        return Ok(());
    }
    let mut link = load_link(ws, pack_id)?.unwrap_or_else(|| look.link.clone());
    link.synced = look.synced_after.clone();
    save_link(ws, pack_id, &link)
}

/// Swap the staged files into the pack, with the version and author chosen
/// for this update. Publishing it is the next step.
pub fn commit_pack(ws: &Workspace, look: &Look, staged: &Staged, chosen: &Chosen) -> Result<()> {
    if !look.for_friends() {
        staged.discard();
        return Ok(());
    }
    let folder = pack_dir(ws, &staged.pack_id);
    let mut config = pack_config(&folder)?;
    chosen.put_into(&mut config);
    put_in_place(ws, &folder, &staged.dir, &staged.instance(), config)?;
    let mut link = load_link(ws, &staged.pack_id)?.unwrap_or_else(|| look.link.clone());
    look.details.agreed(&mut link);
    save_link(ws, &staged.pack_id, &link)
}

/// A new, empty Minecraft pack to link to an instance.
pub fn create_pack(ws: &Workspace, pack_id: &str, name: &str) -> Result<()> {
    if !is_safe_id(pack_id) {
        return Err(invalid(format!("`{pack_id}` isn't a pack id")));
    }
    let folder = pack_dir(ws, pack_id);
    if real_dir(&folder)? {
        return Err(invalid(format!("there is already a pack `{pack_id}`")));
    }
    fs::create_dir_all(&folder).map_err(|e| AdminError::io(&folder, e))?;
    let game = ws.mock().join(MINECRAFT_FOLDER).join("game.json");
    if fs::symlink_metadata(&game).is_err() {
        write_atomic(&game, &to_json(&crate::GameConfig { name: "Minecraft".into(), ..Default::default() }))?;
    }
    let config = PackConfig { name: Some(name.trim().to_owned()), experience: Experience::Minecraft, ..Default::default() };
    write_atomic(&folder.join("pack.json"), &to_json(&config))
}

// ---------------------------------------------------- Configs back to Prism ---

/// Is Minecraft running from this mods folder? It keeps its jars open, so
/// they can't be opened for this program alone. Several are tried, because a
/// virus scanner may be reading one.
#[cfg(windows)]
fn game_open(mods: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    let jars: Vec<PathBuf> = fs::read_dir(mods)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar")))
        .take(3)
        .collect();
    !jars.is_empty()
        && jars.iter().all(|p| {
            let open = fs::OpenOptions::new().read(true).share_mode(0).open(p);
            // Sharing violation, lock violation.
            matches!(open, Err(e) if matches!(e.raw_os_error(), Some(32 | 33)))
        })
}

#[cfg(not(windows))]
fn game_open(_mods: &Path) -> bool {
    false
}

fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AdminError::io(path, e)),
    }
}

/// What [`copy_config`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    Copied,
    /// Prism has the same file already.
    Same,
    /// Prism has a different file, and `replace` wasn't set.
    WouldReplace,
}

/// Where a server config goes in the instance, if Prism can take it. `rel` is
/// the path in the game folder (`config/x.toml`).
fn copy_target(link: &Link, rel: &str) -> Result<PathBuf> {
    let game = game_folder(&link.instance)?;
    let full = format!("{game}/{rel}");
    RelPath::new(full.as_str()).map_err(invalid)?;
    if never(&full) || Excludes::read(&link.instance, &link.keep)?.blocks(&full) {
        return Err(invalid(format!("{rel} is on Prism's list of files that don't ship (.packignore), so it wasn't copied.")));
    }
    if game_open(&link.instance.join(game).join(MODS_FOLDER)) {
        return Err(invalid("Minecraft is open. Close the game first: it may write its own copy of this file when it closes."));
    }
    let mut to = link.instance.clone();
    for part in full.split('/') {
        to.push(part);
        if fs::symlink_metadata(&to).is_ok_and(|m| is_link(&m)) {
            return Err(invalid(format!("{} is a link, so nothing is copied there", to.display())));
        }
    }
    Ok(to)
}

/// Copy one of the server's config files (`config/…` or `defaultconfigs/…`)
/// into the pack's Prism instance, so the next update takes it to friends. A
/// different file there is only replaced when `replace` is set, and is kept in
/// `<workspace>/prism-backups/<stamp>/`. The pack itself isn't touched.
pub fn copy_config(ws: &Workspace, pack_id: &str, server: &Path, rel: &str, replace: bool, stamp: &str) -> Result<Copied> {
    let link = need_link(ws, pack_id)?;
    let lower = rel.to_ascii_lowercase();
    if !(lower.starts_with("config/") || lower.starts_with("defaultconfigs/")) {
        return Err(invalid(format!("{rel} belongs to the server's world, so it doesn't go to friends")));
    }
    let from = modconfig::resolve(server, rel).map_err(|e| invalid(e.to_string()))?;
    let new = fs::read(&from).map_err(|e| AdminError::io(&from, e))?;
    let to = copy_target(&link, rel)?;
    let old = read_if_there(&to)?;
    match &old {
        Some(old) if *old == new => return Ok(Copied::Same),
        Some(_) if !replace => return Ok(Copied::WouldReplace),
        _ => {}
    }
    let make_parent = |path: &Path| match path.parent() {
        Some(dir) => fs::create_dir_all(dir).map_err(|e| AdminError::io(dir, e)),
        None => Ok(()),
    };
    if let Some(old) = old {
        let keep = rel.split('/').fold(ws.root.join(BACKUPS_FOLDER).join(stamp), |p, c| p.join(c));
        make_parent(&keep)?;
        fs::write(&keep, old).map_err(|e| AdminError::io(&keep, e))?;
    }
    make_parent(&to)?;
    write_atomic(&to, &new)?;
    Ok(Copied::Copied)
}

#[cfg(test)]
#[path = "prism_sync_tests.rs"]
mod tests;

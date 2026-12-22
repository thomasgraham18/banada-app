//! A new Minecraft server, from nothing: which versions there are, and
//! downloading one into a folder of its own.
//!
//! Server software comes only from the people who make it (Mojang, Fabric,
//! NeoForge, Paper), over HTTPS, and is checked against the hash they list
//! where they list one (Fabric's launcher has none). The folder is put
//! together beside where it will be and renamed into place at the end, so a
//! failure leaves nothing half made, and a folder with anything in it is
//! never written to.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

use serde::Deserialize;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

use crate::{
    mcprocess::required_java,
    mcserver::{Loader, MODS_FOLDER},
    Error, Result,
};

/// The kinds of server that can be made.
pub const KINDS: [Loader; 4] = [Loader::Vanilla, Loader::Fabric, Loader::NeoForge, Loader::Paper];

const MOJANG: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FABRIC: &str = "https://meta.fabricmc.net/v2";
const NEOFORGE: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const PAPER: &str = "https://fill.papermc.io/v3/projects/paper";
const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;
const MAX_LIST: u64 = 32 * 1024 * 1024;
/// Where a Modrinth pack may fetch its files from (the format's own list).
const PACK_HOSTS: [&str; 4] =
    ["https://cdn.modrinth.com/", "https://github.com/", "https://raw.githubusercontent.com/", "https://gitlab.com/"];

/// What to make.
#[derive(Clone, Debug)]
pub struct NewServer {
    pub kind: Loader,
    /// "26.4.1".
    pub minecraft: String,
    /// The loader's own version (`None`: the newest fitting one).
    pub loader_version: Option<String>,
    /// The folder to make (new, or empty).
    pub folder: PathBuf,
    /// The server's name, shown in Minecraft's list.
    pub name: String,
    /// The owner accepted Minecraft's EULA.
    pub eula: bool,
    /// A `.mrpack` to put on top.
    pub pack: Option<PathBuf>,
    /// `server-port`, when another server here already has 25565.
    pub port: Option<u16>,
}

/// The newest releases first.
#[derive(Clone, Debug, Default)]
pub struct Versions(pub Vec<String>);

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
struct ManifestEntry {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
    sha1: String,
}

#[derive(Deserialize)]
struct VersionJson {
    downloads: VersionDownloads,
    #[serde(rename = "javaVersion")]
    java: Option<JavaVersion>,
}

#[derive(Deserialize)]
struct VersionDownloads {
    server: Option<Download>,
}

#[derive(Deserialize)]
struct Download {
    url: String,
    sha1: String,
}

#[derive(Deserialize)]
struct JavaVersion {
    #[serde(rename = "majorVersion")]
    major: u32,
}

#[derive(Deserialize)]
struct FabricVersion {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Deserialize)]
struct PaperProject {
    versions: std::collections::BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct PaperBuild {
    id: u32,
    #[serde(default)]
    channel: String,
    downloads: std::collections::BTreeMap<String, PaperDownload>,
}

#[derive(Deserialize)]
struct PaperDownload {
    name: String,
    url: String,
    checksums: PaperSums,
}

#[derive(Deserialize)]
struct PaperSums {
    sha256: String,
}

/// The hash a download must have.
enum Sum<'a> {
    Sha1(&'a str),
    Sha256(&'a str),
    Sha512(&'a str),
    /// The maker lists none.
    None,
}

struct Web {
    http: reqwest::blocking::Client,
}

impl Web {
    fn new() -> Result<Web> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(crate::modrinth::user_agent())
            .https_only(true)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| Error::Invalid(format!("Couldn't set up the connection: {e}")))?;
        Ok(Web { http })
    }

    fn open(&self, url: &str) -> Result<reqwest::blocking::Response> {
        let host = url.split('/').nth(2).unwrap_or(url);
        let response = self.http.get(url).send().map_err(|e| Error::Invalid(format!("Couldn't reach {host}: {e}")))?;
        if !response.status().is_success() {
            return Err(Error::Invalid(format!("{host} answered {}", response.status())));
        }
        Ok(response)
    }

    fn bytes(&self, url: &str) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.open(url)?.take(MAX_LIST).read_to_end(&mut out).map_err(|e| Error::Invalid(format!("The download stopped: {e}")))?;
        Ok(out)
    }

    fn json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        serde_json::from_slice(&self.bytes(url)?).map_err(|e| Error::Invalid(format!("Couldn't read the answer from {url}: {e}")))
    }

    /// Download `url` to `to` (which must not exist), checking its hash.
    fn file(&self, url: &str, to: &Path, sum: Sum) -> Result<()> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let mut body = self.open(url)?.take(MAX_DOWNLOAD);
        save_checked(&mut body, to, sum)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn save_checked(from: &mut impl Read, to: &Path, sum: Sum) -> Result<()> {
    let mut file = File::options().write(true).create_new(true).open(to).map_err(|e| Error::io(to, e))?;
    let (mut h1, mut h256, mut h512) = (Sha1::new(), Sha256::new(), Sha512::new());
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = from.read(&mut buf).map_err(|e| Error::Invalid(format!("The download stopped: {e}")))?;
        if n == 0 {
            break;
        }
        match sum {
            Sum::Sha1(_) => h1.update(&buf[..n]),
            Sum::Sha256(_) => h256.update(&buf[..n]),
            Sum::Sha512(_) => h512.update(&buf[..n]),
            Sum::None => {}
        }
        file.write_all(&buf[..n]).map_err(|e| Error::io(to, e))?;
    }
    let (want, got) = match sum {
        Sum::Sha1(w) => (w, hex(&h1.finalize())),
        Sum::Sha256(w) => (w, hex(&h256.finalize())),
        Sum::Sha512(w) => (w, hex(&h512.finalize())),
        Sum::None => return Ok(()),
    };
    if want.eq_ignore_ascii_case(&got) {
        return Ok(());
    }
    drop(file);
    let _ = fs::remove_file(to);
    Err(Error::Invalid(format!("{} didn't arrive intact (its check failed). Try again.", to.file_name().unwrap_or_default().to_string_lossy())))
}

/// A version number or id that is safe in a URL and a file name.
fn plain(v: &str) -> Result<&str> {
    let ok = !v.is_empty() && v.len() < 64 && !v.contains("..") && v.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c));
    ok.then_some(v).ok_or_else(|| Error::Invalid(format!("\"{v}\" isn't a version number")))
}

/// The Minecraft version a NeoForge version is for: `21.1.77` is 1.21.1,
/// `26.4.0.3` is 26.4, `26.4.1.5-beta` is 26.4.1.
pub fn neoforge_minecraft(v: &str) -> Option<String> {
    let number = v.split(['-', '+']).next()?;
    let parts: Vec<u32> = number.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match parts.as_slice() {
        [year, drop, patch, _] if *year >= 26 => {
            Some(if *patch == 0 { format!("{year}.{drop}") } else { format!("{year}.{drop}.{patch}") })
        }
        [major, minor, _] if (20..26).contains(major) => {
            Some(if *minor == 0 { format!("1.{major}") } else { format!("1.{major}.{minor}") })
        }
        _ => None,
    }
}

/// The NeoForge versions in Maven's list, oldest first, without test builds.
fn neoforge_versions(xml: &str) -> Vec<&str> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .filter(|v| !v.contains("alpha") && !v.contains('+') && neoforge_minecraft(v).is_some())
        .collect()
}

/// The newest NeoForge for `minecraft`: a finished one if there is one.
fn neoforge_for<'a>(all: &[&'a str], minecraft: &str) -> Option<&'a str> {
    let fit = |v: &&&str| neoforge_minecraft(v).as_deref() == Some(minecraft);
    let number = |v: &&&str| v.split('-').next().unwrap_or_default().split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    all.iter()
        .filter(fit)
        .filter(|v| !v.contains('-'))
        .max_by_key(number)
        .or_else(|| all.iter().filter(fit).max_by_key(number))
        .copied()
}

fn manifest(web: &Web) -> Result<Manifest> {
    web.json(MOJANG)
}

/// The Minecraft releases a server of this kind can be made for, newest first.
pub fn versions(kind: Loader) -> Result<Versions> {
    let web = Web::new()?;
    let releases: Vec<String> = manifest(&web)?.versions.into_iter().filter(|v| v.kind == "release").map(|v| v.id).collect();
    let have: Vec<String> = match kind {
        Loader::Vanilla => return Ok(Versions(releases)),
        Loader::Fabric => web
            .json::<Vec<FabricVersion>>(&format!("{FABRIC}/versions/game"))?
            .into_iter()
            .filter(|v| v.stable)
            .map(|v| v.version)
            .collect(),
        Loader::NeoForge => {
            let xml = String::from_utf8_lossy(&web.bytes(&format!("{NEOFORGE}/maven-metadata.xml"))?).into_owned();
            neoforge_versions(&xml).into_iter().filter_map(neoforge_minecraft).collect()
        }
        Loader::Paper => web.json::<PaperProject>(PAPER)?.versions.into_values().flatten().collect(),
        _ => return Err(Error::Invalid(format!("{} servers can't be made here", kind.label()))),
    };
    Ok(Versions(releases.into_iter().filter(|r| have.contains(r)).collect()))
}

/// The Java a Minecraft version needs, as Mojang says it.
pub fn java_needed(minecraft: &str) -> u32 {
    let ask = || -> Result<Option<u32>> {
        let web = Web::new()?;
        Ok(version_json(&web, minecraft)?.java.map(|j| j.major))
    };
    ask().ok().flatten().unwrap_or_else(|| required_java(minecraft))
}

fn version_json(web: &Web, minecraft: &str) -> Result<VersionJson> {
    let entry = manifest(web)?
        .versions
        .into_iter()
        .find(|v| v.id == minecraft)
        .ok_or_else(|| Error::Invalid(format!("Mojang lists no Minecraft {minecraft}")))?;
    let mut h = Sha1::new();
    let bytes = web.bytes(&entry.url)?;
    h.update(&bytes);
    if !hex(&h.finalize()).eq_ignore_ascii_case(&entry.sha1) {
        return Err(Error::Invalid("Mojang's version file didn't arrive intact. Try again.".into()));
    }
    serde_json::from_slice(&bytes).map_err(|e| Error::Invalid(format!("Couldn't read Mojang's version file: {e}")))
}

/// Put the server software (and only that) into `dir`: the jar, or NeoForge's
/// libraries and start script.
pub fn install_software(
    dir: &Path,
    kind: Loader,
    minecraft: &str,
    loader_version: Option<&str>,
    java: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<()> {
    let web = Web::new()?;
    let minecraft = plain(minecraft)?;
    let vanilla = |progress: &mut dyn FnMut(&str)| -> Result<()> {
        progress("Downloading Minecraft's server…");
        let server = version_json(&web, minecraft)?
            .downloads
            .server
            .ok_or_else(|| Error::Invalid(format!("Mojang has no server for Minecraft {minecraft}")))?;
        web.file(&server.url, &dir.join("server.jar"), Sum::Sha1(&server.sha1))
    };
    match kind {
        Loader::Vanilla => vanilla(progress),
        Loader::Fabric => {
            // The launcher uses the server.jar beside it.
            vanilla(progress)?;
            progress("Downloading Fabric…");
            let newest = |what: &str| -> Result<String> {
                let list: Vec<FabricVersion> = web.json(&format!("{FABRIC}/versions/{what}"))?;
                list.into_iter()
                    .find(|v| v.stable)
                    .map(|v| v.version)
                    .ok_or_else(|| Error::Invalid(format!("Fabric lists no {what}")))
            };
            let loader = match loader_version {
                Some(v) => v.to_owned(),
                None => newest("loader")?,
            };
            let installer = newest("installer")?;
            let (loader, installer) = (plain(&loader)?, plain(&installer)?);
            let url = format!("{FABRIC}/versions/loader/{minecraft}/{loader}/{installer}/server/jar");
            let name = format!("fabric-server-mc.{minecraft}-loader.{loader}-launcher.{installer}.jar");
            web.file(&url, &dir.join(name), Sum::None)
        }
        Loader::NeoForge => {
            progress("Downloading NeoForge…");
            let version = match loader_version {
                Some(v) => v.to_owned(),
                None => {
                    let xml = String::from_utf8_lossy(&web.bytes(&format!("{NEOFORGE}/maven-metadata.xml"))?).into_owned();
                    neoforge_for(&neoforge_versions(&xml), minecraft)
                        .ok_or_else(|| Error::Invalid(format!("NeoForge has nothing for Minecraft {minecraft} yet")))?
                        .to_owned()
                }
            };
            let version = plain(&version)?;
            let url = format!("{NEOFORGE}/{version}/neoforge-{version}-installer.jar");
            let sum = String::from_utf8_lossy(&web.bytes(&format!("{url}.sha256"))?).trim().to_owned();
            let installer = dir.join(format!("neoforge-{version}-installer.jar"));
            web.file(&url, &installer, Sum::Sha256(&sum))?;
            progress("NeoForge is installing itself (this takes a few minutes)…");
            run_installer(java, &installer, dir)?;
            let _ = fs::remove_file(&installer);
            let _ = fs::remove_file(dir.join(format!("neoforge-{version}-installer.jar.log")));
            let _ = fs::remove_file(dir.join("installer.log"));
            Ok(())
        }
        Loader::Paper => {
            progress("Downloading Paper…");
            let builds: Vec<PaperBuild> = web.json(&format!("{PAPER}/versions/{minecraft}/builds"))?;
            let build = builds
                .iter()
                .filter(|b| b.channel.eq_ignore_ascii_case("STABLE"))
                .max_by_key(|b| b.id)
                .or_else(|| builds.iter().max_by_key(|b| b.id))
                .ok_or_else(|| Error::Invalid(format!("Paper has nothing for Minecraft {minecraft} yet")))?;
            let jar = build
                .downloads
                .get("server:default")
                .ok_or_else(|| Error::Invalid("Paper's answer has no server jar".into()))?;
            let name = plain(&jar.name)?;
            web.file(&jar.url, &dir.join(name), Sum::Sha256(&jar.checksums.sha256))
        }
        _ => Err(Error::Invalid(format!("{} servers can't be made here", kind.label()))),
    }
}

fn run_installer(java: &Path, installer: &Path, dir: &Path) -> Result<()> {
    let mut command = Command::new(java);
    command.arg("-jar").arg(installer).arg("--installServer").current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    let out = command.output().map_err(|e| Error::Invalid(format!("Couldn't run Java: {e}")))?;
    if out.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let last: Vec<&str> = text.lines().rev().take(3).collect();
    Err(Error::Invalid(format!("NeoForge's installer failed: {}", last.into_iter().rev().collect::<Vec<_>>().join(" "))))
}

/// Make the server. Returns its folder.
pub fn create(new: &NewServer, java: &Path, progress: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    if !new.eula {
        return Err(Error::Invalid("Accept Minecraft's EULA first.".into()));
    }
    let folder = &new.folder;
    let empty = |dir: &Path| fs::read_dir(dir).map(|mut d| d.next().is_none());
    match empty(folder) {
        Ok(true) => {}
        Ok(false) => return Err(Error::Invalid(format!("{} already has files in it. Pick a new or empty folder.", folder.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(Error::io(folder, e)),
    }
    let (Some(parent), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(Error::Invalid("Pick a folder to make, not a whole drive.".into()));
    };
    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let mut building = name.to_owned();
    building.push(".banada-new");
    let building = parent.join(building);
    // `create_dir`, not `_all`: a folder that is already there isn't ours.
    fs::create_dir(&building).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => Error::Invalid(format!(
            "{} is left over from an unfinished attempt. Delete it, or pick another folder.",
            building.display()
        )),
        _ => Error::io(&building, e),
    })?;
    let result = build(new, &building, java, progress).and_then(|()| {
        if folder.exists() {
            fs::remove_dir(folder).map_err(|e| Error::io(folder, e))?;
        }
        fs::rename(&building, folder).map_err(|e| Error::io(folder, e))
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&building);
    }
    result.map(|()| folder.clone())
}

fn build(new: &NewServer, dir: &Path, java: &Path, progress: &mut dyn FnMut(&str)) -> Result<()> {
    let pack = new.pack.as_deref().map(Pack::read).transpose()?;
    let (kind, minecraft, loader_version) = match &pack {
        Some(p) => (p.kind, p.minecraft.clone(), p.loader_version.clone()),
        None => (new.kind, new.minecraft.clone(), new.loader_version.clone()),
    };
    install_software(dir, kind, &minecraft, loader_version.as_deref(), java, progress)?;
    if let Some(pack) = &pack {
        pack.unpack(dir, progress)?;
    }
    if kind.uses_mods() {
        let mods = dir.join(MODS_FOLDER);
        fs::create_dir_all(&mods).map_err(|e| Error::io(&mods, e))?;
    }
    let properties = dir.join("server.properties");
    if !properties.exists() {
        let motd: String = new.name.chars().filter(|c| !c.is_control() && *c != '\\').collect();
        fs::write(&properties, format!("motd={motd}\n")).map_err(|e| Error::io(&properties, e))?;
    }
    if let Some(port) = new.port {
        // A pack's server.properties keeps everything else.
        crate::mcserver::save_properties(dir, &[("server-port".to_owned(), port.to_string())])?;
    }
    crate::mcprocess::accept_eula(dir)
}

// ------------------------------------------------------------ Modrinth pack ---

/// A `.mrpack`: what it needs, and what it holds.
#[derive(Debug)]
pub struct Pack {
    pub name: String,
    pub kind: Loader,
    pub minecraft: String,
    pub loader_version: Option<String>,
    files: Vec<PackFile>,
    path: PathBuf,
}

#[derive(Debug, Deserialize)]
struct PackIndex {
    #[serde(default)]
    name: String,
    #[serde(default)]
    files: Vec<PackFile>,
    dependencies: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct PackFile {
    path: String,
    hashes: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
    downloads: Vec<String>,
}

/// A path from a pack, kept inside the server folder.
fn inside(rel: &str) -> Option<PathBuf> {
    let path = Path::new(rel);
    let plain = !rel.is_empty()
        && !rel.contains(['\\', ':'])
        && path.components().all(|c| matches!(c, Component::Normal(p) if !p.to_string_lossy().ends_with(['.', ' '])));
    plain.then(|| path.to_path_buf())
}

/// Programs and scripts beside the server jar decide what gets run, so a pack
/// may not put any there.
fn starts_things(rel: &Path) -> bool {
    let Some(first) = rel.components().next() else { return false };
    let first = first.as_os_str().to_string_lossy().to_ascii_lowercase();
    // The server software's folders, and the panel's own (its backups and undo records).
    if ["libraries", "versions", ".fabric", "banada-backups"].contains(&first.as_str()) {
        return true;
    }
    rel.components().count() == 1
        && (["user_jvm_args.txt", "fabric-server-launcher.properties"].contains(&first.as_str())
            || rel.extension().is_some_and(|e| {
                ["jar", "bat", "cmd", "ps1", "sh", "exe"].iter().any(|x| e.eq_ignore_ascii_case(x))
            }))
}

impl Pack {
    pub fn read(path: &Path) -> Result<Pack> {
        let bad = |what: &str| Error::Invalid(format!("{} isn't a Modrinth pack: {what}", path.display()));
        let file = File::open(path).map_err(|e| Error::io(path, e))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|_| bad("it isn't a zip"))?;
        let mut text = String::new();
        zip.by_name("modrinth.index.json")
            .map_err(|_| bad("it has no modrinth.index.json"))?
            .take(MAX_LIST)
            .read_to_string(&mut text)
            .map_err(|_| bad("its index can't be read"))?;
        let index: PackIndex = serde_json::from_str(&text).map_err(|_| bad("its index can't be read"))?;
        let minecraft = index.dependencies.get("minecraft").cloned().ok_or_else(|| bad("it names no Minecraft version"))?;
        let dep = |k: &str| index.dependencies.get(k).cloned();
        let (kind, loader_version) = if let Some(v) = dep("fabric-loader") {
            (Loader::Fabric, Some(v))
        } else if let Some(v) = dep("neoforge") {
            (Loader::NeoForge, Some(v))
        } else if dep("forge").is_some() || dep("quilt-loader").is_some() {
            return Err(Error::Invalid("This pack is for Forge or Quilt, which can't be set up here yet.".into()));
        } else {
            (Loader::Vanilla, None)
        };
        Ok(Pack { name: index.name, kind, minecraft, loader_version, files: index.files, path: path.to_path_buf() })
    }

    /// Download the pack's server files and copy its overrides into `dir`.
    fn unpack(&self, dir: &Path, progress: &mut dyn FnMut(&str)) -> Result<()> {
        let web = Web::new()?;
        let wanted: Vec<&PackFile> = self.files.iter().filter(|f| f.env.get("server").map(String::as_str) != Some("unsupported")).collect();
        for (i, f) in wanted.iter().enumerate() {
            let rel = inside(&f.path).filter(|r| !starts_things(r));
            let rel = rel.ok_or_else(|| Error::Invalid(format!("The pack wants a file in an odd place: {}", f.path)))?;
            let url = f
                .downloads
                .iter()
                .find(|u| PACK_HOSTS.iter().any(|h| u.starts_with(h)))
                .ok_or_else(|| Error::Invalid(format!("{} is hosted somewhere packs aren't allowed to use", f.path)))?;
            let sum = f.hashes.get("sha512").ok_or_else(|| Error::Invalid(format!("{} has no check", f.path)))?;
            progress(&format!("Downloading the pack's files, {} of {}…", i + 1, wanted.len()));
            web.file(url, &dir.join(rel), Sum::Sha512(sum))?;
        }
        progress("Unpacking the pack's settings…");
        let file = File::open(&self.path).map_err(|e| Error::io(&self.path, e))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| Error::Invalid(format!("The pack is damaged: {e}")))?;
        // server-overrides second: it wins over overrides.
        for top in ["overrides/", "server-overrides/"] {
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(|e| Error::Invalid(format!("The pack is damaged: {e}")))?;
                let Ok(name) = entry.name().map(|n| n.into_owned()) else { continue };
                let Some(rest) = name.strip_prefix(top) else { continue };
                if entry.is_dir() || entry.is_symlink() {
                    continue;
                }
                let Some(rel) = inside(rest).filter(|r| !starts_things(r)) else { continue };
                let out = dir.join(rel);
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }
                let mut f = File::create(&out).map_err(|e| Error::io(&out, e))?;
                io::copy(&mut entry, &mut f).map_err(|e| Error::io(&out, e))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-mccreate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_neoforge_numbering() {
        assert_eq!(neoforge_minecraft("21.1.77").as_deref(), Some("1.21.1"));
        assert_eq!(neoforge_minecraft("21.0.5-beta").as_deref(), Some("1.21"));
        assert_eq!(neoforge_minecraft("26.4.0.3").as_deref(), Some("26.4"));
        assert_eq!(neoforge_minecraft("26.4.1.5-beta").as_deref(), Some("26.4.1"));
        assert_eq!(neoforge_minecraft("0.25w14craftmine.3"), None);
        let xml = "<version>26.4.0.1-beta</version><version>26.4.0.2</version><version>26.4.0.10-beta</version>\
                   <version>26.4.1.5-beta</version><version>26.1.0.0-alpha.1+snapshot-1</version>";
        let all = neoforge_versions(xml);
        assert_eq!(all.len(), 4);
        assert_eq!(neoforge_for(&all, "26.4"), Some("26.4.0.2"));
        assert_eq!(neoforge_for(&all, "26.4.1"), Some("26.4.1.5-beta"));
        assert_eq!(neoforge_for(&all, "26.3"), None);
    }

    #[test]
    fn keeps_a_packs_paths_inside() {
        for bad in ["", "../x", "/etc/x", "mods/../../x", "C:/x", "mods\\x.jar", "mods/x.jar.", "mods./x"] {
            assert!(inside(bad).is_none(), "{bad}");
        }
        assert!(inside("mods/a.jar").is_some());
        assert!(starts_things(Path::new("run.bat")) && starts_things(Path::new("server.JAR")));
        for no in ["user_jvm_args.txt", "libraries/a.jar", "Banada-Backups/x/update.json"] {
            assert!(starts_things(Path::new(no)), "{no}");
        }
        assert!(!starts_things(Path::new("mods/a.jar")) && !starts_things(Path::new("server.properties")));
    }

    #[test]
    fn a_folder_with_files_is_left_alone() {
        let dir = temp("full");
        fs::write(dir.join("keep.txt"), "mine").unwrap();
        let new = NewServer {
            kind: Loader::Vanilla,
            minecraft: "26.4".into(),
            loader_version: None,
            folder: dir.clone(),
            name: "x".into(),
            eula: true,
            pack: None,
            port: None,
        };
        assert!(create(&new, Path::new("java"), &mut |_| {}).is_err());
        assert!(create(&NewServer { eula: false, folder: dir.join("new"), ..new }, Path::new("java"), &mut |_| {}).is_err());
        assert_eq!(fs::read_to_string(dir.join("keep.txt")).unwrap(), "mine");
        assert!(!dir.join("new").exists());
    }

    /// Talks to the real sites and makes real servers in a scratch folder:
    /// `cargo test -p mccp-core creates_real_servers -- --ignored`.
    #[test]
    #[ignore = "downloads from Mojang, Fabric, NeoForge and Paper"]
    fn creates_real_servers() {
        let java = PathBuf::from(std::env::var("JAVA").unwrap_or_else(|_| "java".into()));
        // KINDS_ONLY=Vanilla,NeoForge narrows it.
        let only = std::env::var("KINDS_ONLY").unwrap_or_default();
        for kind in KINDS.into_iter().filter(|k| only.is_empty() || only.split(',').any(|o| o == k.label())) {
            let minecraft = versions(kind).unwrap().0[0].clone();
            let folder = temp("real").join(kind.label());
            let new = NewServer {
                kind,
                minecraft: minecraft.clone(),
                loader_version: None,
                folder: folder.clone(),
                name: "Scratch".into(),
                eula: true,
                pack: None,
            port: None,
            };
            create(&new, &java, &mut |s| println!("{s}")).unwrap();
            let info = crate::mcserver::detect(&folder).unwrap();
            println!("{kind:?} {minecraft}: {info:?}");
            assert_eq!(info.loader, kind);
            assert!(info.launch.is_some());
        }
    }
}

//! Modrinth (modrinth.com, the open mod site) for the server's mods: which
//! installed mods have a newer version for this loader and Minecraft
//! version, updating them, and searching for mods to add.
//!
//! Mods are matched by the SHA-512 of the jar, so only files that came from
//! Modrinth are recognised. Downloads come only from Modrinth's CDN over
//! HTTPS and are checked against the hash Modrinth lists before they are put
//! in place. An updated mod's old jar is moved to `mods/.removed/<time>/`,
//! never deleted, and nothing is ever overwritten.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Deserialize;
use sha2::{Digest, Sha512};

use crate::{
    mcserver::{Loader, DISABLED_SUFFIX, MODS_FOLDER},
    Error, Result,
};

pub const API: &str = "https://api.modrinth.com/v2";
/// Mods come only from here.
const CDN_PREFIX: &str = "https://cdn.modrinth.com/";
/// Folder (inside `mods/`) that replaced jars move to.
pub const REMOVED_FOLDER: &str = ".removed";
const MAX_JAR: u64 = 512 * 1024 * 1024;

/// Modrinth's name for a loader (`None`: not a mod loader).
pub fn loader_name(loader: Loader) -> Option<&'static str> {
    match loader {
        Loader::Fabric => Some("fabric"),
        Loader::Forge => Some("forge"),
        Loader::NeoForge => Some("neoforge"),
        _ => None,
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct VersionFile {
    pub hashes: BTreeMap<String, String>,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Dependency {
    pub project_id: Option<String>,
    pub dependency_type: String,
}

/// One version of a project.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
}

impl Version {
    /// The jar to install: the primary file, else the first jar.
    pub fn jar(&self) -> Option<&VersionFile> {
        self.files
            .iter()
            .find(|f| f.primary && f.filename.to_ascii_lowercase().ends_with(".jar"))
            .or_else(|| self.files.iter().find(|f| f.filename.to_ascii_lowercase().ends_with(".jar")))
    }

    /// Projects this version needs that aren't in `have`.
    pub fn missing_dependencies<'a>(&'a self, have: &[String]) -> Vec<&'a str> {
        self.dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
            .filter_map(|d| d.project_id.as_deref())
            .filter(|id| !have.iter().any(|h| h == id))
            .collect()
    }
}

/// A search result.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub server_side: String,
    #[serde(default)]
    pub client_side: String,
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Vec<Hit>,
}

/// An installed mod Modrinth knows, and its newest fitting version.
#[derive(Clone, Debug, PartialEq)]
pub struct ModUpdate {
    /// The jar's file name in `mods/`.
    pub file: String,
    pub current: Version,
    /// `None` when the installed one is already the newest.
    pub newer: Option<Version>,
}

/// The newest-version check, for every jar given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateReport {
    /// Jars Modrinth knows (by file name).
    pub known: Vec<ModUpdate>,
    /// Jars Modrinth doesn't know (not from Modrinth, or changed).
    pub unknown: Vec<String>,
}

impl UpdateReport {
    pub fn updates(&self) -> impl Iterator<Item = &ModUpdate> {
        self.known.iter().filter(|m| m.newer.is_some())
    }

    /// Modrinth project ids of everything installed that it knows.
    pub fn project_ids(&self) -> Vec<String> {
        self.known.iter().map(|m| m.current.project_id.clone()).collect()
    }
}

/// The name sent to Modrinth with every request. Modrinth asks each app to
/// name itself, so each app that uses this crate sets its own once at startup.
static USER_AGENT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Name this app to Modrinth (for example "banada-admin/0.8.2"). Only the
/// first call counts.
pub fn set_user_agent(agent: impl Into<String>) {
    let _ = USER_AGENT.set(agent.into());
}

pub(crate) fn user_agent() -> String {
    USER_AGENT.get().cloned().unwrap_or_else(|| concat!("mccp/", env!("CARGO_PKG_VERSION")).to_owned())
}

/// Talks to Modrinth's API.
pub struct Client {
    http: reqwest::blocking::Client,
    base: String,
}

impl Client {
    pub fn new() -> Result<Client> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| Error::Invalid(format!("Couldn't set up the connection to Modrinth: {e}")))?;
        Ok(Client { http, base: API.to_owned() })
    }

    fn post(&self, url: &str, body: serde_json::Value) -> Result<Vec<u8>> {
        let response = self
            .http
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .map_err(net_error)?;
        read_ok(response)
    }

    /// Which jars have a newer version for this loader and Minecraft version.
    pub fn check_updates(&self, jars: &[(String, String)], loader: &str, minecraft: &str) -> Result<UpdateReport> {
        if jars.is_empty() {
            return Ok(UpdateReport::default());
        }
        let hashes: Vec<&str> = jars.iter().map(|(_, h)| h.as_str()).collect();
        let current: BTreeMap<String, Version> = json(&self.post(
            &format!("{}/version_files", self.base),
            serde_json::json!({ "hashes": hashes, "algorithm": "sha512" }),
        )?)?;
        let latest: BTreeMap<String, Version> = json(&self.post(
            &format!("{}/version_files/update", self.base),
            serde_json::json!({ "hashes": hashes, "algorithm": "sha512", "loaders": [loader], "game_versions": [minecraft] }),
        )?)?;
        Ok(build_report(jars, current, latest))
    }

    /// Mods for this loader and Minecraft version that run on a server.
    pub fn search(&self, query: &str, loader: &str, minecraft: &str) -> Result<Vec<Hit>> {
        let facets = serde_json::json!([
            ["project_type:mod"],
            [format!("categories:{loader}")],
            [format!("versions:{minecraft}")],
            ["server_side:required", "server_side:optional"]
        ])
        .to_string();
        let response = self
            .http
            .get(format!("{}/search", self.base))
            .query(&[("query", query), ("facets", facets.as_str()), ("limit", "20")])
            .send()
            .map_err(net_error)?;
        let found: SearchResponse = json(&read_ok(response)?)?;
        Ok(found.hits)
    }

    /// The newest version of a project for this loader and Minecraft version.
    pub fn best_version(&self, project_id: &str, loader: &str, minecraft: &str) -> Result<Option<Version>> {
        if project_id.is_empty() || !project_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(Error::Invalid(format!("\"{project_id}\" isn't a Modrinth project id")));
        }
        let loaders = serde_json::json!([loader]).to_string();
        let versions = serde_json::json!([minecraft]).to_string();
        let response = self
            .http
            .get(format!("{}/project/{project_id}/version", self.base))
            .query(&[("loaders", loaders.as_str()), ("game_versions", versions.as_str())])
            .send()
            .map_err(net_error)?;
        let list: Vec<Version> = json(&read_ok(response)?)?;
        Ok(list.into_iter().next())
    }

    /// Projects' titles, for naming dependencies.
    pub fn project_titles(&self, ids: &[&str]) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Project {
            title: String,
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids = serde_json::json!(ids).to_string();
        let response = self.http.get(format!("{}/projects", self.base)).query(&[("ids", ids.as_str())]).send().map_err(net_error)?;
        let projects: Vec<Project> = json(&read_ok(response)?)?;
        Ok(projects.into_iter().map(|p| p.title).collect())
    }

    /// Download one of Modrinth's files (only from its CDN).
    pub fn download(&self, url: &str) -> Result<Vec<u8>> {
        check_url(url)?;
        let response = self.http.get(url).send().map_err(net_error)?;
        if !response.status().is_success() {
            return Err(Error::Invalid(format!("Modrinth's download answered {}", response.status())));
        }
        let mut bytes = Vec::new();
        response
            .take(MAX_JAR + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Invalid(format!("The download from Modrinth broke off: {e}")))?;
        if bytes.len() as u64 > MAX_JAR {
            return Err(Error::Invalid("That file is far too big for a mod.".into()));
        }
        Ok(bytes)
    }
}

fn net_error(e: reqwest::Error) -> Error {
    Error::Invalid(format!("Couldn't reach Modrinth: {e}"))
}

fn read_ok(response: reqwest::blocking::Response) -> Result<Vec<u8>> {
    let status = response.status();
    let bytes = response.bytes().map_err(net_error)?.to_vec();
    if !status.is_success() {
        return Err(Error::Invalid(format!("Modrinth answered {status}")));
    }
    Ok(bytes)
}

fn json<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|e| Error::Json { what: "Modrinth's answer".into(), source: e })
}

/// Put the two lookups together, by hash.
fn build_report(jars: &[(String, String)], current: BTreeMap<String, Version>, latest: BTreeMap<String, Version>) -> UpdateReport {
    let mut report = UpdateReport::default();
    for (file, hash) in jars {
        match current.get(hash) {
            Some(now) => {
                let newer = latest.get(hash).filter(|v| v.id != now.id && v.project_id == now.project_id).cloned();
                report.known.push(ModUpdate { file: file.clone(), current: now.clone(), newer });
            }
            None => report.unknown.push(file.clone()),
        }
    }
    report
}

/// Only Modrinth's own CDN, over HTTPS, with no tricks in the path.
pub fn check_url(url: &str) -> Result<()> {
    let ok = url.starts_with(CDN_PREFIX) && !url.contains("..") && !url.contains('@') && !url[CDN_PREFIX.len()..].contains("//");
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(format!("Refused to download from {url}: mods come only from Modrinth's CDN.")))
    }
}

pub fn sha512_hex(bytes: &[u8]) -> String {
    Sha512::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha512_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| Error::io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// (file name, SHA-512) of every jar in `<server>/mods`, on or off.
pub fn hash_mods(server: &Path) -> Result<Vec<(String, String)>> {
    let mods = crate::mcserver::list_mods(server)?;
    let dir = server.join(MODS_FOLDER);
    mods.iter().map(|m| Ok((m.file.clone(), sha512_file(&dir.join(&m.file))?))).collect()
}

/// A jar file name Modrinth gave that is safe to use in `mods/`.
fn safe_jar_name(name: &str) -> Result<String> {
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
        && name.to_ascii_lowercase().ends_with(".jar");
    if plain {
        Ok(name.to_owned())
    } else {
        Err(Error::Invalid(format!("Modrinth's file name \"{name}\" isn't a plain jar name")))
    }
}

/// Check downloaded bytes against what Modrinth lists for the file.
fn verify(file: &VersionFile, bytes: &[u8]) -> Result<()> {
    let Some(want) = file.hashes.get("sha512") else {
        return Err(Error::Invalid(format!("Modrinth lists no SHA-512 for {}", file.filename)));
    };
    if file.size != 0 && file.size != bytes.len() as u64 {
        return Err(Error::Invalid(format!("{} came down the wrong size", file.filename)));
    }
    if !sha512_hex(bytes).eq_ignore_ascii_case(want) {
        return Err(Error::Invalid(format!("{} didn't match Modrinth's checksum, so it wasn't used", file.filename)));
    }
    Ok(())
}

/// Write `bytes` as a new file `name` in `dir`, never replacing one: written
/// under a temporary name, then moved in only if the name is still free.
fn place_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let target = dir.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        return Err(Error::Invalid(format!("There's already a {name} in the mods folder")));
    }
    let tmp = dir.join(format!("{name}.banada-download"));
    fs::write(&tmp, bytes).map_err(|e| Error::io(&tmp, e))?;
    if fs::symlink_metadata(&target).is_ok() {
        let _ = fs::remove_file(&tmp);
        return Err(Error::Invalid(format!("There's already a {name} in the mods folder")));
    }
    fs::rename(&tmp, &target).map_err(|e| Error::io(&target, e))?;
    Ok(target)
}

/// Move a jar out of the way, into `mods/.removed/<stamp>/`.
pub fn set_aside(server: &Path, file: &str, stamp: &str) -> Result<PathBuf> {
    if file.is_empty() || file.contains(['/', '\\', ':']) || file == "." || file == ".." {
        return Err(Error::Invalid(format!("\"{file}\" isn't a file name in the mods folder")));
    }
    let mods = server.join(MODS_FOLDER);
    let from = mods.join(file);
    match fs::symlink_metadata(&from) {
        Ok(m) if m.is_file() => {}
        _ => return Err(Error::Invalid(format!("{file} isn't in the mods folder"))),
    }
    let dir = mods.join(REMOVED_FOLDER).join(stamp);
    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let mut to = dir.join(file);
    let mut n = 1;
    while fs::symlink_metadata(&to).is_ok() {
        to = dir.join(format!("{file}.{n}"));
        n += 1;
    }
    fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
    Ok(to)
}

/// Replace an installed jar with `version`'s: download (through `fetch`),
/// verify, put the old jar aside, move the new one in. A turned-off mod stays
/// off. Returns the new file name.
pub fn apply_update(
    server: &Path,
    old_file: &str,
    version: &Version,
    stamp: &str,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>>,
) -> Result<String> {
    let file = version.jar().ok_or_else(|| Error::Invalid(format!("{} has no jar to download", version.version_number)))?;
    check_url(&file.url)?;
    let mut name = safe_jar_name(&file.filename)?;
    if old_file.to_ascii_lowercase().ends_with(DISABLED_SUFFIX) {
        name.push_str(DISABLED_SUFFIX);
    }
    let bytes = fetch(&file.url)?;
    verify(file, &bytes)?;
    let mods = server.join(MODS_FOLDER);
    let same_name = name.eq_ignore_ascii_case(old_file);
    if !same_name && fs::symlink_metadata(mods.join(&name)).is_ok() {
        return Err(Error::Invalid(format!("There's already a {name} in the mods folder")));
    }
    let aside = set_aside(server, old_file, stamp)?;
    match place_new(&mods, &name, &bytes) {
        Ok(_) => Ok(name),
        Err(e) => {
            // Put the old one back so the server still has the mod.
            let _ = fs::rename(&aside, mods.join(old_file));
            Err(e)
        }
    }
}

/// Add a mod: download `version`'s jar into `mods/` (never replacing a file).
pub fn install(server: &Path, version: &Version, fetch: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<String> {
    let file = version.jar().ok_or_else(|| Error::Invalid(format!("{} has no jar to download", version.version_number)))?;
    check_url(&file.url)?;
    let name = safe_jar_name(&file.filename)?;
    let mods = server.join(MODS_FOLDER);
    fs::create_dir_all(&mods).map_err(|e| Error::io(&mods, e))?;
    if fs::symlink_metadata(mods.join(&name)).is_ok() || fs::symlink_metadata(mods.join(format!("{name}{DISABLED_SUFFIX}"))).is_ok() {
        return Err(Error::Invalid(format!("{name} is already in the mods folder")));
    }
    let bytes = fetch(&file.url)?;
    verify(file, &bytes)?;
    place_new(&mods, &name, &bytes)?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-modrinth-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        dir
    }

    fn version(id: &str, project: &str, number: &str, filename: &str, bytes: &[u8]) -> Version {
        Version {
            id: id.into(),
            project_id: project.into(),
            name: number.into(),
            version_number: number.into(),
            files: vec![VersionFile {
                hashes: [("sha512".to_owned(), sha512_hex(bytes))].into_iter().collect(),
                url: format!("https://cdn.modrinth.com/data/{project}/versions/{id}/{filename}"),
                filename: filename.into(),
                primary: true,
                size: bytes.len() as u64,
            }],
            dependencies: vec![Dependency { project_id: Some("fabric-api-id".into()), dependency_type: "required".into() }],
            loaders: vec!["fabric".into()],
            game_versions: vec!["1.21.1".into()],
        }
    }

    #[test]
    fn reads_modrinth_answers() {
        let text = r#"{"abc": {"id": "v1", "project_id": "AANobbMI", "name": "Sodium 0.6.0", "version_number": "mc1.21.1-0.6.0-fabric",
            "files": [{"hashes": {"sha512": "abc", "sha1": "x"}, "url": "https://cdn.modrinth.com/data/AANobbMI/versions/v1/sodium.jar",
            "filename": "sodium.jar", "primary": true, "size": 3}], "dependencies": [], "loaders": ["fabric"], "game_versions": ["1.21.1"],
            "extra": "ignored"}}"#;
        let map: BTreeMap<String, Version> = json(text.as_bytes()).unwrap();
        let v = &map["abc"];
        assert_eq!(v.jar().unwrap().filename, "sodium.jar");
        let hits: SearchResponse = json(br#"{"hits": [{"project_id": "P1", "slug": "lithium", "title": "Lithium", "downloads": 5,
            "server_side": "optional", "client_side": "optional"}], "total_hits": 1}"#).unwrap();
        assert_eq!(hits.hits[0].title, "Lithium");
    }

    #[test]
    fn reports_updates_by_hash() {
        let jars = vec![("a.jar".to_owned(), "ha".to_owned()), ("b.jar".to_owned(), "hb".to_owned()), ("c.jar".to_owned(), "hc".to_owned())];
        let a1 = version("a1", "A", "1.0", "a.jar", b"a");
        let a2 = version("a2", "A", "2.0", "a2.jar", b"a2");
        let b1 = version("b1", "B", "1.0", "b.jar", b"b");
        let current = [("ha".to_owned(), a1), ("hb".to_owned(), b1.clone())].into_iter().collect();
        let latest = [("ha".to_owned(), a2.clone()), ("hb".to_owned(), b1)].into_iter().collect();
        let report = build_report(&jars, current, latest);
        assert_eq!(report.unknown, ["c.jar"]);
        let updates: Vec<_> = report.updates().collect();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].file, "a.jar");
        assert_eq!(updates[0].newer.as_ref(), Some(&a2));
        assert_eq!(report.project_ids(), ["A", "B"]);
        assert_eq!(a2.missing_dependencies(&report.project_ids()), ["fabric-api-id"]);
    }

    #[test]
    fn downloads_only_from_the_cdn() {
        assert!(check_url("https://cdn.modrinth.com/data/A/versions/1/a.jar").is_ok());
        for bad in [
            "http://cdn.modrinth.com/data/a.jar",
            "https://cdn.modrinth.com.evil.example/a.jar",
            "https://evil.example/https://cdn.modrinth.com/",
            "https://cdn.modrinth.com/../x.jar",
            "https://cdn.modrinth.com@evil.example/a.jar",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn updates_a_mod_keeping_the_old_jar() {
        let dir = temp("update");
        fs::write(dir.join("mods/a-1.0.jar"), b"old").unwrap();
        fs::write(dir.join("mods/b-1.0.jar.disabled"), b"oldb").unwrap();
        let new = version("a2", "A", "2.0", "a-2.0.jar", b"new");
        let fetch = |url: &str| -> Result<Vec<u8>> {
            assert!(url.ends_with("a-2.0.jar") || url.ends_with("b-2.0.jar"));
            Ok(if url.ends_with("a-2.0.jar") { b"new".to_vec() } else { b"newb".to_vec() })
        };
        assert_eq!(apply_update(&dir, "a-1.0.jar", &new, "2026-12-20_10-00-00", &fetch).unwrap(), "a-2.0.jar");
        assert_eq!(fs::read(dir.join("mods/a-2.0.jar")).unwrap(), b"new");
        assert!(!dir.join("mods/a-1.0.jar").exists());
        assert_eq!(fs::read(dir.join("mods/.removed/2026-12-20_10-00-00/a-1.0.jar")).unwrap(), b"old");

        // A turned-off mod stays off.
        let newb = version("b2", "B", "2.0", "b-2.0.jar", b"newb");
        assert_eq!(apply_update(&dir, "b-1.0.jar.disabled", &newb, "2026-12-20_10-00-00", &fetch).unwrap(), "b-2.0.jar.disabled");
        assert_eq!(fs::read(dir.join("mods/b-2.0.jar.disabled")).unwrap(), b"newb");
        assert!(!dir.join("mods/a-2.0.jar.banada-download").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bad_download_changes_nothing() {
        let dir = temp("bad");
        fs::write(dir.join("mods/a-1.0.jar"), b"old").unwrap();
        let new = version("a2", "A", "2.0", "a-2.0.jar", b"new");
        let tampered = |_: &str| -> Result<Vec<u8>> { Ok(b"evil".to_vec()) };
        assert!(apply_update(&dir, "a-1.0.jar", &new, "s", &tampered).is_err());
        assert_eq!(fs::read(dir.join("mods/a-1.0.jar")).unwrap(), b"old");
        assert!(!dir.join("mods/.removed").exists());
        assert!(!dir.join("mods/a-2.0.jar").exists());

        // A name that would leave the folder is refused before downloading.
        let mut sneaky = version("a3", "A", "3.0", "..\\..\\evil.jar", b"new");
        sneaky.files[0].filename = "..\\..\\evil.jar".into();
        let never = |_: &str| -> Result<Vec<u8>> { panic!("must not download") };
        assert!(apply_update(&dir, "a-1.0.jar", &sneaky, "s", &never).is_err());
        assert!(install(&dir, &sneaky, &never).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn installs_a_new_mod_without_replacing() {
        let dir = temp("install");
        let v = version("l1", "L", "1.0", "lithium.jar", b"lith");
        let fetch = |_: &str| -> Result<Vec<u8>> { Ok(b"lith".to_vec()) };
        assert_eq!(install(&dir, &v, &fetch).unwrap(), "lithium.jar");
        assert_eq!(fs::read(dir.join("mods/lithium.jar")).unwrap(), b"lith");
        assert!(install(&dir, &v, &fetch).is_err(), "already there");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn hashes_files() {
        let dir = temp("hash");
        fs::write(dir.join("mods/x.jar"), b"abc").unwrap();
        let hashes = hash_mods(&dir).unwrap();
        assert_eq!(hashes, [("x.jar".to_owned(), sha512_hex(b"abc"))]);
        assert!(sha512_hex(b"abc").starts_with("ddaf35a193617aba"));
        let _ = fs::remove_dir_all(dir);
    }

    /// Talks to the real Modrinth: `cargo test -p banada-admin live_modrinth -- --ignored`.
    #[test]
    #[ignore]
    fn live_modrinth() {
        let c = Client::new().unwrap();
        let hits = c.search("lithium", "fabric", "1.21.1").unwrap();
        let lithium = hits.iter().find(|h| h.slug == "lithium").expect("lithium is found");
        let v = c.best_version(&lithium.project_id, "fabric", "1.21.1").unwrap().expect("a version for 1.21.1");
        let jar = v.jar().unwrap();
        check_url(&jar.url).unwrap();
        let bytes = c.download(&jar.url).unwrap();
        verify(jar, &bytes).unwrap();
        let hash = sha512_hex(&bytes);
        let report = c.check_updates(&[("lithium.jar".into(), hash)], "fabric", "1.21.1").unwrap();
        assert_eq!(report.known.len(), 1);
        assert!(report.known[0].newer.is_none(), "the newest is already the newest");
    }
}

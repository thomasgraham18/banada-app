//! Keeping the server's mods in step with the Minecraft pack friends install.
//!
//! The pack is one of the owner's Minecraft packs in the workspace
//! (`mock/minecraft/<id>/INSTANCE/`, Prism's layout). Mods are matched by
//! their mod id, or by file name when a jar has no metadata. Mods made only
//! for players' games (Fabric `"environment": "client"`) are left off the
//! server; mods only for servers aren't expected in the pack.
//!
//! Only the server's `mods` folder is ever changed, and only by copying a jar
//! in from the pack (never replacing a file) or moving one aside into
//! `mods/.removed/<time>/`. The pack is only read, except by [`push_config`],
//! which copies one of the server's config files into it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use banada_core::minecraft::{read_pack_file, MinecraftInfo, INSTANCE_LOCATION, PACK_FILE};

use crate::{
    mcserver::{list_mods_in, ModInfo, ServerInfo, DISABLED_SUFFIX, MODS_FOLDER},
    modconfig,
    modrinth::set_aside,
    AdminError, Result,
};

/// The pack's instance folder and its mods folder.
pub fn pack_mods_dir(pack_dir: &Path) -> Option<PathBuf> {
    let instance = pack_dir.join(INSTANCE_LOCATION);
    [".minecraft", "minecraft"]
        .iter()
        .map(|game| instance.join(game).join(MODS_FOLDER))
        .find(|d| fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()))
}

/// What the pack says it is (Minecraft and loader versions, server address).
pub fn pack_info(pack_dir: &Path) -> Option<MinecraftInfo> {
    let bytes = fs::read(pack_dir.join(INSTANCE_LOCATION).join(PACK_FILE)).ok()?;
    read_pack_file(&bytes).ok()
}

/// A mod in both places, at different versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Differs {
    pub pack: ModInfo,
    pub server: ModInfo,
}

/// How the server's mods compare with the pack's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// In the pack (and turned on), not on the server, and not client-only.
    pub missing_on_server: Vec<ModInfo>,
    /// In the pack, but turned off on the server (the server's jar).
    pub off_on_server: Vec<ModInfo>,
    /// In both, different versions or files.
    pub differs: Vec<Differs>,
    /// On the server (turned on) but not in the pack, and not server-only:
    /// friends may be refused when they join.
    pub only_on_server: Vec<ModInfo>,
    /// Client-only mods in the pack (fine; listed for reassurance).
    pub client_only: Vec<ModInfo>,
    /// Server-only mods on the server (fine).
    pub server_only: Vec<ModInfo>,
    /// Mods that match.
    pub same: usize,
    /// Plain-English differences in Minecraft or loader version.
    pub mismatches: Vec<String>,
}

impl SyncReport {
    pub fn in_step(&self) -> bool {
        self.missing_on_server.is_empty() && self.off_on_server.is_empty() && self.differs.is_empty() && self.only_on_server.is_empty() && self.mismatches.is_empty()
    }
}

/// The key two jars are matched by.
fn key(m: &ModInfo) -> String {
    match &m.id {
        Some(id) => format!("id:{}", id.to_lowercase()),
        None => format!("file:{}", m.file.to_lowercase().trim_end_matches(DISABLED_SUFFIX).to_owned()),
    }
}

/// Compare the two lists of mods (turned-off mods on either side are ignored).
pub fn compare(pack: &[ModInfo], server: &[ModInfo]) -> SyncReport {
    compare_with(pack, server, &|p, s| p.size == s.size)
}

/// `same_file` says whether two jars that claim the same version really are
/// the same: a jar built again often keeps its version number.
fn compare_with(pack: &[ModInfo], server: &[ModInfo], same_file: &dyn Fn(&ModInfo, &ModInfo) -> bool) -> SyncReport {
    let mut report = SyncReport::default();
    let pack: Vec<&ModInfo> = pack.iter().filter(|m| m.enabled).collect();
    let server_off: Vec<&ModInfo> = server.iter().filter(|m| !m.enabled).collect();
    let server: Vec<&ModInfo> = server.iter().filter(|m| m.enabled).collect();
    for p in &pack {
        let k = key(p);
        match server.iter().find(|s| key(s) == k) {
            Some(s) => {
                let same_version = match (&p.version, &s.version) {
                    (Some(a), Some(b)) => a == b,
                    _ => p.file.eq_ignore_ascii_case(&s.file),
                };
                if same_version && same_file(p, s) {
                    report.same += 1;
                } else {
                    report.differs.push(Differs { pack: (*p).clone(), server: (*s).clone() });
                }
            }
            None if p.client_only() => report.client_only.push((*p).clone()),
            None => match server_off.iter().find(|s| key(s) == k) {
                Some(off) => report.off_on_server.push((*off).clone()),
                None => report.missing_on_server.push((*p).clone()),
            },
        }
    }
    for s in &server {
        let k = key(s);
        if pack.iter().any(|p| key(p) == k) {
            continue;
        }
        if s.server_only() {
            report.server_only.push((*s).clone());
        } else {
            report.only_on_server.push((*s).clone());
        }
    }
    report
}

/// Minecraft and loader differences between the pack and the server.
pub fn version_mismatches(pack: &MinecraftInfo, server: &ServerInfo) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(mc) = &server.minecraft_version {
        if !mc.eq_ignore_ascii_case(&pack.minecraft_version) {
            out.push(format!("The pack is for Minecraft {}, the server runs {mc}.", pack.minecraft_version));
        }
    }
    let server_loader = server.loader.label();
    match &pack.loader {
        Some(l) if server.loader.uses_mods() && !l.eq_ignore_ascii_case(server_loader) => {
            out.push(format!("The pack uses {l}, the server {server_loader}."));
        }
        Some(l) if !server.loader.uses_mods() => {
            out.push(format!("The pack uses {l}, but the server ({server_loader}) doesn't load mods."));
        }
        Some(l) => {
            if let (Some(a), Some(b)) = (&pack.loader_version, &server.loader_version) {
                if a != b {
                    out.push(format!("The pack has {l} {a}, the server {b}."));
                }
            }
        }
        None if server.loader.uses_mods() => out.push(format!("The pack is plain Minecraft, the server runs {server_loader}.")),
        None => {}
    }
    out
}

/// Read both sides and compare them.
pub fn check(server: &Path, server_info: &ServerInfo, pack_dir: &Path) -> Result<SyncReport> {
    let Some(pack_mods) = pack_mods_dir(pack_dir) else {
        return Err(AdminError::Invalid("That pack has no mods folder (INSTANCE\\.minecraft\\mods).".into()));
    };
    let pack = list_mods_in(&pack_mods)?;
    let srv = crate::mcserver::list_mods(server)?;
    let server_mods = server.join(MODS_FOLDER);
    let same_file = |p: &ModInfo, s: &ModInfo| {
        let bytes = |path: PathBuf| fs::read(path).ok();
        p.size == s.size && bytes(pack_mods.join(&p.file)) == bytes(server_mods.join(&s.file))
    };
    let mut report = compare_with(&pack, &srv, &same_file);
    if let Some(info) = pack_info(pack_dir) {
        report.mismatches = version_mismatches(&info, server_info);
    }
    Ok(report)
}

fn plain_jar(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != ".."
        && name.to_ascii_lowercase().ends_with(".jar")
}

/// Copy a jar from the pack's mods folder into the server's, never replacing
/// a file. Returns the name it got.
pub fn copy_to_server(server: &Path, pack_dir: &Path, file: &str) -> Result<String> {
    if !plain_jar(file) {
        return Err(AdminError::Invalid(format!("\"{file}\" isn't a turned-on mod jar in the pack")));
    }
    let from_dir = pack_mods_dir(pack_dir).ok_or_else(|| AdminError::Invalid("The pack has no mods folder.".into()))?;
    let from = from_dir.join(file);
    match fs::symlink_metadata(&from) {
        Ok(m) if m.is_file() => {}
        _ => return Err(AdminError::Invalid(format!("{file} isn't in the pack's mods folder"))),
    }
    let dir = server.join(MODS_FOLDER);
    fs::create_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
    let to = dir.join(file);
    if fs::symlink_metadata(&to).is_ok() || fs::symlink_metadata(dir.join(format!("{file}{DISABLED_SUFFIX}"))).is_ok() {
        return Err(AdminError::Invalid(format!("{file} is already in the server's mods folder")));
    }
    let tmp = dir.join(format!("{file}.banada-copy"));
    fs::copy(&from, &tmp).map_err(|e| AdminError::io(&from, e))?;
    if fs::symlink_metadata(&to).is_ok() {
        let _ = fs::remove_file(&tmp);
        return Err(AdminError::Invalid(format!("{file} is already in the server's mods folder")));
    }
    fs::rename(&tmp, &to).map_err(|e| AdminError::io(&to, e))?;
    Ok(file.to_owned())
}

/// What [`push_config`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    Copied,
    /// The pack has the same file already.
    Same,
    /// The pack has a different file, and `replace` wasn't set.
    WouldReplace,
}

/// Copy one of the server's config files (`config/…` or `defaultconfigs/…`)
/// to the same place in the pack's game folder.
pub fn push_config(server: &Path, pack_dir: &Path, rel: &str, replace: bool) -> Result<Pushed> {
    let lower = rel.to_ascii_lowercase();
    if !(lower.starts_with("config/") || lower.starts_with("defaultconfigs/")) {
        return Err(AdminError::Invalid(format!("{rel} belongs to the server's world, so it doesn't go in the pack")));
    }
    let from = modconfig::resolve(server, rel).map_err(|e| AdminError::Invalid(e.to_string()))?;
    let bytes = fs::read(&from).map_err(|e| AdminError::io(&from, e))?;
    let game = pack_mods_dir(pack_dir)
        .and_then(|mods| mods.parent().map(Path::to_path_buf))
        .ok_or_else(|| AdminError::Invalid("The pack has no mods folder.".into()))?;
    // No link on the way, so the copy can't land outside the pack.
    let mut to = game;
    for part in rel.split('/') {
        to.push(part);
        if fs::symlink_metadata(&to).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(AdminError::Invalid(format!("{} is a link, so nothing is copied there", to.display())));
        }
    }
    match fs::read(&to) {
        Ok(old) if old == bytes => return Ok(Pushed::Same),
        Ok(_) if !replace => return Ok(Pushed::WouldReplace),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(AdminError::io(&to, e)),
    }
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).map_err(|e| AdminError::io(dir, e))?;
    }
    crate::mcprocess::write_replacing(&to, &bytes).map_err(|e| AdminError::Invalid(e.to_string()))?;
    Ok(Pushed::Copied)
}

/// Use the pack's version of a mod on the server: the server's jar moves to
/// `mods/.removed/<stamp>/`, then the pack's is copied in. If the copy fails,
/// the server's jar comes back.
pub fn use_pack_version(server: &Path, pack_dir: &Path, server_file: &str, pack_file: &str, stamp: &str) -> Result<String> {
    if !plain_jar(pack_file) {
        return Err(AdminError::Invalid(format!("\"{pack_file}\" isn't a turned-on mod jar in the pack")));
    }
    let aside = set_aside(server, server_file, stamp)?;
    match copy_to_server(server, pack_dir, pack_file) {
        Ok(name) => Ok(name),
        Err(e) => {
            let _ = fs::rename(&aside, server.join(MODS_FOLDER).join(server_file));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcserver::{Eula, Loader};
    use std::io::Write;

    fn m(file: &str, id: Option<&str>, version: Option<&str>, env: Option<&str>) -> ModInfo {
        ModInfo {
            file: file.into(),
            enabled: !file.ends_with(".disabled"),
            size: 1,
            id: id.map(Into::into),
            name: file.into(),
            version: version.map(Into::into),
            kinds: Vec::new(),
            environment: env.map(Into::into),
        }
    }

    #[test]
    fn compares_pack_and_server() {
        let pack = vec![
            m("sodium.jar", Some("sodium"), Some("0.6"), Some("client")),
            m("lithium.jar", Some("lithium"), Some("0.14"), Some("*")),
            m("create.jar", Some("create"), Some("6.0"), None),
            m("jei.jar", Some("jei"), Some("19.1"), None),
            m("plain.jar", None, None, None),
            m("off.jar.disabled", Some("off"), Some("1"), None),
        ];
        let server = vec![
            m("lithium-new.jar", Some("lithium"), Some("0.14"), None),
            m("jei.jar", Some("jei"), Some("19.0"), None),
            m("plain.jar", None, None, None),
            m("spark.jar", Some("spark"), Some("1.10"), Some("server")),
            m("extra.jar", Some("extra"), Some("1"), None),
            m("create.jar.disabled", Some("create"), Some("6.0"), None),
        ];
        let r = compare(&pack, &server);
        let names = |v: &[ModInfo]| v.iter().map(|m| m.file.clone()).collect::<Vec<_>>();
        assert!(r.missing_on_server.is_empty());
        assert_eq!(names(&r.off_on_server), ["create.jar.disabled"]);
        assert_eq!(names(&r.client_only), ["sodium.jar"]);
        assert_eq!(r.differs.len(), 1);
        assert_eq!(r.differs[0].server.file, "jei.jar");
        assert_eq!(names(&r.only_on_server), ["extra.jar"]);
        assert_eq!(names(&r.server_only), ["spark.jar"]);
        assert_eq!(r.same, 2);
        assert!(!r.in_step());
        assert!(compare(&[], &[]).in_step());
        // Built again without a new version number: not the same.
        let rebuilt = ModInfo { size: 2, ..m("jei.jar", Some("jei"), Some("19.1"), None) };
        assert_eq!(compare(&pack[3..4], &[rebuilt]).differs.len(), 1);
    }

    #[test]
    fn pushes_a_config_into_the_pack() {
        let dir = std::env::temp_dir().join(format!("banada-pushconfig-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (server, pack) = (dir.join("server"), dir.join("pack"));
        let game = pack.join(INSTANCE_LOCATION).join(".minecraft");
        fs::create_dir_all(server.join("config/jei")).unwrap();
        fs::create_dir_all(server.join("world/serverconfig")).unwrap();
        fs::write(server.join("config/jei/a.toml"), "a = 1\n").unwrap();
        fs::write(server.join("world/serverconfig/b.toml"), "b = 1\n").unwrap();
        fs::write(server.join("server.properties"), "").unwrap();
        // No game folder in the pack yet.
        assert!(push_config(&server, &pack, "config/jei/a.toml", false).is_err());
        fs::create_dir_all(game.join("mods")).unwrap();
        assert_eq!(push_config(&server, &pack, "config/jei/a.toml", false).unwrap(), Pushed::Copied);
        assert_eq!(push_config(&server, &pack, "config/jei/a.toml", false).unwrap(), Pushed::Same);
        fs::write(server.join("config/jei/a.toml"), "a = 2\n").unwrap();
        assert_eq!(push_config(&server, &pack, "config/jei/a.toml", false).unwrap(), Pushed::WouldReplace);
        assert_eq!(fs::read_to_string(game.join("config/jei/a.toml")).unwrap(), "a = 1\n");
        assert_eq!(push_config(&server, &pack, "config/jei/a.toml", true).unwrap(), Pushed::Copied);
        assert_eq!(fs::read_to_string(game.join("config/jei/a.toml")).unwrap(), "a = 2\n");
        // Only config files, and only the shared ones.
        for rel in ["world/serverconfig/b.toml", "server.properties", "config/../server.properties"] {
            assert!(push_config(&server, &pack, rel, true).is_err(), "{rel}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn spots_version_mismatches() {
        let pack = MinecraftInfo {
            minecraft_version: "1.21.1".into(),
            loader: Some("Fabric".into()),
            loader_version: Some("0.16.5".into()),
            ..Default::default()
        };
        let mut server = ServerInfo {
            folder: PathBuf::new(),
            loader: Loader::Fabric,
            loader_version: Some("0.16.5".into()),
            minecraft_version: Some("1.21.1".into()),
            launch: None,
            jars: Vec::new(),
            scripts: Vec::new(),
            eula: Eula::Accepted,
            properties: None,
            has_mods_folder: true,
            notes: Vec::new(),
        };
        assert!(version_mismatches(&pack, &server).is_empty());
        server.loader_version = Some("0.16.9".into());
        server.minecraft_version = Some("1.21.4".into());
        assert_eq!(version_mismatches(&pack, &server).len(), 2);
        server.loader = Loader::NeoForge;
        assert!(version_mismatches(&pack, &server).iter().any(|t| t.contains("NeoForge")));
    }

    #[test]
    fn copies_jars_from_the_pack_without_replacing() {
        let root = std::env::temp_dir().join(format!("banada-mcsync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let pack = root.join("pack");
        let server = root.join("server");
        let pmods = pack.join("INSTANCE/.minecraft/mods");
        fs::create_dir_all(&pmods).unwrap();
        fs::create_dir_all(server.join("mods")).unwrap();
        let mut w = zip::ZipWriter::new(fs::File::create(pmods.join("create.jar")).unwrap());
        w.start_file("META-INF/mods.toml", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"[[mods]]\nmodId=\"create\"\nversion=\"6.0\"\n").unwrap();
        w.finish().unwrap();
        fs::write(pmods.join("jei-19.1.jar"), b"new jei").unwrap();
        fs::write(server.join("mods/jei-19.0.jar"), b"old jei").unwrap();

        assert_eq!(pack_mods_dir(&pack), Some(pmods.clone()));
        assert_eq!(copy_to_server(&server, &pack, "create.jar").unwrap(), "create.jar");
        assert!(server.join("mods/create.jar").is_file());
        assert!(copy_to_server(&server, &pack, "create.jar").is_err(), "never replaces");
        assert!(copy_to_server(&server, &pack, "../../pack/x.jar").is_err());
        assert!(copy_to_server(&server, &pack, "missing.jar").is_err());

        assert_eq!(use_pack_version(&server, &pack, "jei-19.0.jar", "jei-19.1.jar", "t1").unwrap(), "jei-19.1.jar");
        assert_eq!(fs::read(server.join("mods/jei-19.1.jar")).unwrap(), b"new jei");
        assert_eq!(fs::read(server.join("mods/.removed/t1/jei-19.0.jar")).unwrap(), b"old jei");
        // A failed copy puts the server's jar back.
        fs::write(server.join("mods/a.jar"), b"a").unwrap();
        assert!(use_pack_version(&server, &pack, "a.jar", "missing.jar", "t2").is_err());
        assert_eq!(fs::read(server.join("mods/a.jar")).unwrap(), b"a");
        // The pack was only read.
        assert!(pmods.join("jei-19.1.jar").is_file());
        let _ = fs::remove_dir_all(root);
    }
}

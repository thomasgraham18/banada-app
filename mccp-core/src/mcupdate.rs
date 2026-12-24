//! Moving a server to another Minecraft version, and taking it back.
//!
//! The order is what keeps it safe. Everything is downloaded into a staging
//! folder first, so a failed download changes nothing. The world is backed
//! up. Then the old software and mods are *moved* (never deleted) into
//! `banada-backups/before-update-<time>/`, with a journal written ahead of
//! each step, so a swap that stops half way, and "Undo update" later, both
//! put back exactly what was there. Settings (`config`, `defaultconfigs`,
//! `server.properties`) are copied there too.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    mcbackup::{self, BACKUPS_FOLDER},
    mccreate,
    mcserver::{self, Loader, ServerInfo, MODS_FOLDER},
    modrinth::{self, Version},
    Error, Result,
};

const PREFIX: &str = "before-update-";
const JOURNAL: &str = "update.json";
/// The settings copied aside, since a newer mod may rewrite them.
const SETTINGS: [&str; 3] = ["config", "defaultconfigs", "server.properties"];

/// How one mod stands for the version being moved to.
#[derive(Clone, Debug, PartialEq)]
pub enum Fit {
    /// Modrinth has a jar for it.
    Update(Version),
    /// The installed jar already says it works there.
    Fine,
    /// Modrinth knows the mod and has nothing for that version yet.
    NotReady,
    /// Not from Modrinth: nothing can be said.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModFit {
    /// The jar in `mods/`.
    pub file: String,
    pub name: String,
    pub fit: Fit,
}

/// What an update did, enough to take it back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Journal {
    pub from: String,
    pub to: String,
    /// The world backup made first (`None`: there was no world yet).
    pub world: Option<String>,
    /// Moved from the server folder into the journal's folder (relative paths).
    moved: Vec<String>,
    /// Put into the server folder.
    added: Vec<String>,
    /// Mods turned off, by their file name before.
    disabled: Vec<String>,
    #[serde(default)]
    undone: bool,
    /// Every step of the swap was done. `false`: it was cut off part way.
    #[serde(default)]
    pub finished: bool,
}

/// What [`check`] found for each enabled mod, for `minecraft`.
pub fn check(server: &Path, loader: Loader, minecraft: &str) -> Result<Vec<ModFit>> {
    let Some(loader_name) = modrinth::loader_name(loader) else { return Ok(Vec::new()) };
    let mods: Vec<_> = mcserver::list_mods(server)?.into_iter().filter(|m| m.enabled).collect();
    let mut jars = Vec::new();
    for m in &mods {
        jars.push((m.file.clone(), modrinth::sha512_file(&server.join(MODS_FOLDER).join(&m.file))?));
    }
    let report = modrinth::Client::new()?.check_updates(&jars, loader_name, minecraft)?;
    Ok(mods
        .into_iter()
        .map(|m| {
            let fit = match report.known.iter().find(|k| k.file == m.file) {
                Some(k) => fit_of(&k.current, k.newer.as_ref(), loader_name, minecraft),
                None => Fit::Unknown,
            };
            ModFit { file: m.file, name: m.name, fit }
        })
        .collect())
}

fn fit_of(current: &Version, newer: Option<&Version>, loader: &str, minecraft: &str) -> Fit {
    match newer {
        Some(v) if v.game_versions.iter().any(|g| g == minecraft) => Fit::Update(v.clone()),
        _ if current.game_versions.iter().any(|g| g == minecraft) && current.loaders.iter().any(|l| l == loader) => Fit::Fine,
        _ => Fit::NotReady,
    }
}

/// Is this top-level name part of the server software (not the owner's)?
fn is_software(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let jar = lower.ends_with(".jar")
        && (lower == "server.jar"
            || ["minecraft_server.", "fabric-server", "paper-", "neoforge-"].iter().any(|p| lower.starts_with(p)));
    jar || ["libraries", "versions", ".fabric", "run.bat", "run.sh", "fabric-server-launcher.properties"].contains(&lower.as_str())
}

fn names(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| Error::io(dir, e))? {
        out.push(entry.map_err(|e| Error::io(dir, e))?.file_name().to_string_lossy().into_owned());
    }
    out.sort();
    Ok(out)
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    if exists(to) {
        return Err(Error::Invalid(format!("{} is in the way", to.display())));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    fs::rename(from, to).map_err(|e| Error::io(from, e))
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let Ok(meta) = fs::symlink_metadata(from) else { return Ok(()) };
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
        for name in names(from)? {
            copy_tree(&from.join(&name), &to.join(&name))?;
        }
    } else if meta.is_file() {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        fs::copy(from, to).map_err(|e| Error::io(from, e))?;
    }
    Ok(())
}

fn write_journal(dir: &Path, journal: &Journal) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(journal).map_err(|e| Error::Json { what: "the update's journal".into(), source: e })?;
    crate::mcprocess::write_replacing(&dir.join(JOURNAL), &bytes)
}

/// The newest update that hasn't been undone: its folder and journal.
pub fn last_update(server: &Path) -> Option<(PathBuf, Journal)> {
    let backups = server.join(BACKUPS_FOLDER);
    let (dir, journal) = names(&backups).ok()?.into_iter().rev().filter(|n| n.starts_with(PREFIX)).find_map(|n| {
        let dir = backups.join(n);
        let journal: Journal = serde_json::from_slice(&fs::read(dir.join(JOURNAL)).ok()?).ok()?;
        Some((dir, journal))
    })?;
    (!journal.undone).then_some((dir, journal))
}

/// The software and mod jars for the new version, ready to be swapped in.
pub struct Staged {
    dir: PathBuf,
    /// (old jar, new jar's file name).
    mods: Vec<(String, String)>,
}

/// Download everything the new version needs. The server folder isn't changed
/// beyond the staging folder inside `banada-backups`.
pub fn stage(
    server: &Path,
    info: &ServerInfo,
    minecraft: &str,
    fits: &[ModFit],
    java: &Path,
    stamp: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<Staged> {
    let dir = server.join(BACKUPS_FOLDER).join(format!("update-staging-{stamp}"));
    fs::create_dir_all(dir.parent().unwrap_or(server)).map_err(|e| Error::io(&dir, e))?;
    fs::create_dir(&dir).map_err(|e| Error::io(&dir, e))?;
    let result = (|| -> Result<Vec<(String, String)>> {
        let software = dir.join("software");
        fs::create_dir(&software).map_err(|e| Error::io(&software, e))?;
        mccreate::install_software(&software, info.loader, minecraft, None, java, progress)?;
        let jars = dir.join(MODS_FOLDER);
        fs::create_dir(&jars).map_err(|e| Error::io(&jars, e))?;
        let client = modrinth::Client::new()?;
        let mut mods = Vec::new();
        for m in fits {
            let Fit::Update(version) = &m.fit else { continue };
            progress(&format!("Downloading {}…", m.name));
            // `install` checks the hash and the file name, and puts it in `<dir>/mods`.
            let name = modrinth::install(&dir, version, &|url| client.download(url))?;
            mods.push((m.file.clone(), name));
        }
        Ok(mods)
    })();
    match result {
        Ok(mods) => Ok(Staged { dir, mods }),
        Err(e) => {
            let _ = fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

/// Back up, then swap the staged files in. The server must be stopped. If a
/// step fails, what was done is put back.
pub fn apply(
    server: &Path,
    info: &ServerInfo,
    minecraft: &str,
    staged: Staged,
    fits: &[ModFit],
    stamp: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<Journal> {
    let result = swap(server, info, minecraft, &staged, fits, stamp, progress);
    // What is left in there was never used.
    let _ = fs::remove_dir_all(&staged.dir);
    result
}

fn swap(
    server: &Path,
    info: &ServerInfo,
    minecraft: &str,
    staged: &Staged,
    fits: &[ModFit],
    stamp: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<Journal> {
    let level = info
        .properties
        .as_ref()
        .and_then(|p| p.get("level-name"))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or("world")
        .to_owned();
    let mut journal = Journal {
        from: info.minecraft_version.clone().unwrap_or_default(),
        to: minecraft.to_owned(),
        ..Journal::default()
    };
    let worlds = mcbackup::world_folders(server, &level);
    for name in [level.clone(), format!("{level}_nether"), format!("{level}_the_end")] {
        if exists(&server.join(&name)) && !worlds.contains(&name) {
            return Err(Error::Invalid(format!(
                "The world \"{name}\" can't be backed up (it is a link, or not a plain folder name), so nothing was updated."
            )));
        }
    }
    // Every name the swap needs must be free before anything moves.
    let in_the_way = |name: &str| {
        Error::Invalid(format!("mods/{name} is in the way. Keep one of the two and try again. Nothing was changed."))
    };
    for (i, (_, new)) in staged.mods.iter().enumerate() {
        let taken = exists(&server.join(MODS_FOLDER).join(new)) && !staged.mods.iter().any(|(old, _)| old == new);
        if taken || staged.mods[..i].iter().any(|(_, other)| other == new) {
            return Err(in_the_way(new));
        }
    }
    for m in fits.iter().filter(|m| m.fit == Fit::NotReady) {
        let off = format!("{}{}", m.file, mcserver::DISABLED_SUFFIX);
        if exists(&server.join(MODS_FOLDER).join(&off)) {
            return Err(in_the_way(&off));
        }
    }
    if !worlds.is_empty() {
        progress("Backing up the world…");
        // Not an automatic backup: the schedule never clears it away.
        let zip = mcbackup::backup(server, &level, stamp, false, &mut |_| {})?;
        journal.world = zip.file_name().map(|n| n.to_string_lossy().into_owned());
        if let Some(name) = &journal.world {
            let why = crate::mcnotes::Why::BeforeUpdate(minecraft.to_owned());
            let note = crate::mcnotes::Note { why, minecraft: info.minecraft_version.clone(), mods: crate::mcnotes::mods_now(server) };
            // Only words about the backup: without them it is still a backup.
            let _ = crate::mcnotes::write(server, name, &note);
        }
    }
    progress("Putting the new version in place…");
    let keep = server.join(BACKUPS_FOLDER).join(format!("{PREFIX}{stamp}"));
    fs::create_dir(&keep).map_err(|e| Error::io(&keep, e))?;
    for name in SETTINGS {
        copy_tree(&server.join(name), &keep.join("settings").join(name))?;
    }
    write_journal(&keep, &journal)?;

    let steps = |journal: &mut Journal| -> Result<()> {
        let software = staged.dir.join("software");
        let new = names(&software)?;
        let aside: Vec<String> = names(server)?.into_iter().filter(|n| is_software(n)).collect();
        for name in aside {
            journal.moved.push(name.clone());
            write_journal(&keep, journal)?;
            rename(&server.join(&name), &keep.join(&name))?;
        }
        for name in new {
            // The owner's own files (their JVM settings, say) stay.
            if exists(&server.join(&name)) {
                continue;
            }
            journal.added.push(name.clone());
            write_journal(&keep, journal)?;
            rename(&software.join(&name), &server.join(&name))?;
        }
        // All the old jars first: a new one may take another's old name.
        for (old, _) in &staged.mods {
            let old_rel = format!("{MODS_FOLDER}/{old}");
            journal.moved.push(old_rel.clone());
            write_journal(&keep, journal)?;
            rename(&server.join(&old_rel), &keep.join(&old_rel))?;
        }
        for (_, new) in &staged.mods {
            let new_rel = format!("{MODS_FOLDER}/{new}");
            journal.added.push(new_rel.clone());
            write_journal(&keep, journal)?;
            rename(&staged.dir.join(&new_rel), &server.join(&new_rel))?;
        }
        for m in fits.iter().filter(|m| m.fit == Fit::NotReady) {
            journal.disabled.push(m.file.clone());
            write_journal(&keep, journal)?;
            mcserver::set_mod_enabled(server, &m.file, false)?;
        }
        Ok(())
    };
    let done = steps(&mut journal).and_then(|()| {
        journal.finished = true;
        write_journal(&keep, &journal)
    });
    if let Err(e) = done {
        let back = put_back(server, &keep, &journal, stamp);
        if back.is_ok() {
            // Nothing to undo any more.
            let _ = fs::rename(keep.join(JOURNAL), keep.join("rolled-back.json"));
        }
        return Err(match back {
            Ok(()) => Error::Invalid(format!("The update stopped and everything was put back: {e}")),
            Err(undo) => Error::Invalid(format!(
                "The update stopped ({e}) and couldn't put everything back ({undo}). The old files are in {}.",
                keep.display()
            )),
        });
    }
    Ok(journal)
}

/// Move the new files aside and the old ones back. Safe to run on a journal
/// whose last step never happened.
fn put_back(server: &Path, keep: &Path, journal: &Journal, stamp: &str) -> Result<()> {
    let newer = keep.join(format!("undone-{stamp}"));
    for rel in &journal.added {
        // An old file not yet moved away may have the same name: leave it.
        let replaced = journal.moved.contains(rel) && !exists(&keep.join(rel));
        if !replaced && exists(&server.join(rel)) {
            rename(&server.join(rel), &newer.join(rel))?;
        }
    }
    for rel in &journal.moved {
        if exists(&keep.join(rel)) {
            rename(&keep.join(rel), &server.join(rel))?;
        }
    }
    for file in &journal.disabled {
        let off = format!("{file}{}", mcserver::DISABLED_SUFFIX);
        if exists(&server.join(MODS_FOLDER).join(&off)) {
            mcserver::set_mod_enabled(server, &off, true)?;
        }
    }
    Ok(())
}

/// Take the last update back: the old software, mods, settings and world.
/// What the newer version made is moved aside, not deleted. The server must
/// be stopped.
pub fn undo(server: &Path, level_name: &str, stamp: &str) -> Result<Journal> {
    let (keep, mut journal) =
        last_update(server).ok_or_else(|| Error::Invalid("There's no update to take back.".into()))?;
    // The journal is a file in the server folder: trust no path in it that leaves it.
    let plain = |rel: &String| {
        !rel.contains(['\\', ':']) && Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)))
    };
    if !journal.moved.iter().chain(&journal.added).all(plain) || !journal.disabled.iter().all(|f| plain(f) && !f.contains('/')) {
        return Err(Error::Invalid(format!("{} names files outside the server, so it wasn't used.", keep.display())));
    }
    // The world first: it is the step that can refuse, and it checks before
    // it moves anything.
    if let Some(world) = &journal.world {
        mcbackup::restore(server, world, level_name, stamp)?;
    }
    put_back(server, &keep, &journal, stamp)?;
    let newer = keep.join(format!("undone-{stamp}")).join("settings");
    for name in SETTINGS {
        let old = keep.join("settings").join(name);
        if !exists(&old) {
            continue;
        }
        if exists(&server.join(name)) {
            rename(&server.join(name), &newer.join(name))?;
        }
        copy_tree(&old, &server.join(name))?;
    }
    journal.undone = true;
    write_journal(&keep, &journal)?;
    Ok(journal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-mcupdate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn read(dir: &Path, rel: &str) -> String {
        fs::read_to_string(dir.join(rel)).unwrap_or_default()
    }

    #[test]
    fn an_update_and_its_undo() {
        let s = temp("swap");
        write(&s, "server.jar", "old server");
        write(&s, "fabric-server-mc.26.3-loader.1-launcher.1.jar", "old fabric");
        write(&s, "server.properties", "motd=hi");
        write(&s, "eula.txt", "eula=true");
        write(&s, "config/a.toml", "old setting");
        write(&s, "mods/up-1.jar", "up1");
        write(&s, "mods/late.jar", "late");
        write(&s, "world/level.dat", "old world");
        let staging = s.join("banada-backups/update-staging-x");
        write(&staging, "software/server.jar", "new server");
        write(&staging, "software/fabric-server-mc.26.4-loader.2-launcher.1.jar", "new fabric");
        write(&staging, "mods/up-2.jar", "up2");
        let info = mcserver::detect(&s).unwrap();
        let fit = |file: &str, fit| ModFit { file: file.into(), name: file.into(), fit };
        let fits = [fit("late.jar", Fit::NotReady)];
        let staged = Staged { dir: staging.clone(), mods: vec![("up-1.jar".into(), "up-2.jar".into())] };
        let journal = apply(&s, &info, "26.4", staged, &fits, "2026-01-01_00-00-00", &mut |_| {}).unwrap();
        assert_eq!(journal.to, "26.4");
        assert_eq!(read(&s, "server.jar"), "new server");
        assert!(!s.join("fabric-server-mc.26.3-loader.1-launcher.1.jar").exists());
        assert_eq!(read(&s, "mods/up-2.jar"), "up2");
        assert!(!s.join("mods/up-1.jar").exists());
        assert!(s.join("mods/late.jar.disabled").exists());
        assert!(!staging.exists());

        // The new version plays on and rewrites things.
        write(&s, "world/level.dat", "new world");
        write(&s, "config/a.toml", "new setting");
        undo(&s, "world", "2026-01-02_00-00-00").unwrap();
        assert_eq!(read(&s, "server.jar"), "old server");
        assert_eq!(read(&s, "fabric-server-mc.26.3-loader.1-launcher.1.jar"), "old fabric");
        assert!(!s.join("fabric-server-mc.26.4-loader.2-launcher.1.jar").exists());
        assert_eq!(read(&s, "mods/up-1.jar"), "up1");
        assert!(!s.join("mods/up-2.jar").exists());
        assert_eq!(read(&s, "mods/late.jar"), "late");
        assert_eq!(read(&s, "config/a.toml"), "old setting");
        assert_eq!(read(&s, "world/level.dat"), "old world");
        assert!(last_update(&s).is_none());
    }

    #[test]
    fn a_swap_that_fails_puts_everything_back() {
        let s = temp("fail");
        write(&s, "server.jar", "old server");
        write(&s, "mods/a.jar", "a");
        let staging = s.join("banada-backups/update-staging-x");
        write(&staging, "software/server.jar", "new server");
        let info = mcserver::detect(&s).unwrap();
        // The new jar was never downloaded: the mod step fails.
        let staged = Staged { dir: staging, mods: vec![("a.jar".into(), "b.jar".into())] };
        assert!(apply(&s, &info, "26.4", staged, &[], "2026-01-01_00-00-00", &mut |_| {}).is_err());
        assert_eq!(read(&s, "server.jar"), "old server");
        assert_eq!(read(&s, "mods/a.jar"), "a");
    }

    #[test]
    fn a_jar_is_fine_only_if_it_says_so() {
        let v = |id: &str, games: &[&str]| Version {
            id: id.into(),
            project_id: "p".into(),
            name: String::new(),
            version_number: id.into(),
            files: Vec::new(),
            dependencies: Vec::new(),
            loaders: vec!["fabric".into()],
            game_versions: games.iter().map(|g| (*g).to_owned()).collect(),
        };
        let old = v("1", &["26.3"]);
        let both = v("1", &["26.3", "26.4"]);
        let new = v("2", &["26.4"]);
        assert_eq!(fit_of(&old, Some(&new), "fabric", "26.4"), Fit::Update(new.clone()));
        assert_eq!(fit_of(&both, None, "fabric", "26.4"), Fit::Fine);
        assert_eq!(fit_of(&old, None, "fabric", "26.4"), Fit::NotReady);
    }

    #[test]
    fn an_owners_jar_in_the_way_changes_nothing() {
        let s = temp("clash");
        write(&s, "server.jar", "old server");
        write(&s, "mods/a.jar", "a");
        write(&s, "mods/b.jar", "mine");
        let staging = s.join("banada-backups/update-staging-x");
        write(&staging, "software/server.jar", "new server");
        write(&staging, "mods/b.jar", "new");
        let info = mcserver::detect(&s).unwrap();
        let staged = Staged { dir: staging, mods: vec![("a.jar".into(), "b.jar".into())] };
        assert!(apply(&s, &info, "26.4", staged, &[], "2026-01-01_00-00-00", &mut |_| {}).is_err());
        assert_eq!(read(&s, "mods/b.jar"), "mine");
        assert_eq!(read(&s, "mods/a.jar"), "a");
        assert_eq!(read(&s, "server.jar"), "old server");
        assert!(last_update(&s).is_none());
    }

    /// A real server, updated and taken back, in a scratch folder:
    /// `cargo test -p mccp-core updates_a_real_server -- --ignored`.
    #[test]
    #[ignore = "downloads from Mojang and NeoForge"]
    fn updates_a_real_server() {
        use crate::mccreate::{create, NewServer};
        let java = PathBuf::from(std::env::var("JAVA").unwrap_or_else(|_| "java".into()));
        for (kind, from, to) in [(Loader::Vanilla, "26.3", "26.4.1"), (Loader::NeoForge, "26.3", "26.4.1")] {
            let folder = temp("real").join(kind.label());
            let new = NewServer {
                kind,
                minecraft: from.into(),
                loader_version: None,
                folder: folder.clone(),
                name: "Scratch".into(),
                eula: true,
                pack: None,
                port: None,
            };
            create(&new, &java, &mut |_| {}).unwrap();
            write(&folder, "world/level.dat", "old world");
            let say = &mut |s: &str| println!("{s}");
            let info = mcserver::detect(&folder).unwrap();
            let staged = stage(&folder, &info, to, &[], &java, "2026-01-01_00-00-00", say).unwrap();
            apply(&folder, &info, to, staged, &[], "2026-01-01_00-00-00", say).unwrap();
            let now = mcserver::detect(&folder).unwrap();
            assert_eq!(now.minecraft_version.as_deref(), Some(to), "{now:?}");
            assert!(now.launch.is_some());
            undo(&folder, "world", "2026-01-02_00-00-00").unwrap();
            assert_eq!(mcserver::detect(&folder).unwrap().minecraft_version.as_deref(), Some(from));
            assert_eq!(read(&folder, "world/level.dat"), "old world");
        }
    }
}

//! Turning (location key, relative path) into a real location on disk, safely.
//!
//! Two layers of protection:
//! 1. `RelPath` already rejected `..`, absolute paths, etc. (text rules).
//! 2. Here we check the real disk: no folder along the way may be a symlink
//!    or junction, because those could redirect a write somewhere else.
//!
//! Each location's *base* folder is trusted once found (it came from Windows,
//! Steam, the player, or the record of an earlier install). Everything the
//! manifest adds below it (a subfolder, a file path) is link-checked, and
//! checked again right before writing (`Places::recheck`).

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::{
    detect::steam,
    error::{Error, Result},
    manifest::{parse_custom_path, CustomStart, Location, LocationKind, Manifest, RelPath},
};

// ----------------------------------------------------------- KnownFolders ---

/// The standard Windows folders (Documents, Downloads, ...). Built from the
/// system for real use, or by hand in tests (so tests never touch the real
/// Documents folder). A folder Windows doesn't report is simply absent.
#[derive(Clone, Debug, Default)]
pub struct KnownFolders(BTreeMap<LocationKind, PathBuf>);

impl KnownFolders {
    /// Ask Windows. `dirs` uses the Known Folder API, so moved or
    /// OneDrive-redirected folders are found where they really are.
    pub fn from_system() -> Self {
        let home = dirs::home_dir();
        let program_data = std::env::var_os("PROGRAMDATA").map(PathBuf::from);
        let pairs = [
            (LocationKind::Documents, dirs::document_dir()),
            (LocationKind::Downloads, dirs::download_dir()),
            (LocationKind::Desktop, dirs::desktop_dir()),
            (LocationKind::Pictures, dirs::picture_dir()),
            (LocationKind::Music, dirs::audio_dir()),
            (LocationKind::Videos, dirs::video_dir()),
            (LocationKind::AppData, dirs::data_dir()),
            (LocationKind::LocalAppData, dirs::data_local_dir()),
            (LocationKind::ProgramData, program_data),
            // `dirs` has no Saved Games; this is where Windows puts it unless moved.
            (LocationKind::SavedGames, home.as_ref().map(|h| h.join("Saved Games"))),
            (LocationKind::Home, home),
        ];
        let mut folders = KnownFolders::default();
        for (kind, path) in pairs {
            if let Some(path) = path {
                folders.set(kind, path);
            }
        }
        folders
    }

    /// Fake folders below `dir`, one per kind (tests).
    pub fn under(dir: &Path) -> Self {
        let mut folders = KnownFolders::default();
        for kind in LocationKind::ALL.into_iter().filter(|k| k.is_known_folder()) {
            folders.set(kind, dir.join(format!("{kind:?}").to_lowercase()));
        }
        folders
    }

    /// Only absolute paths are kept: a relative one would mean "the current folder".
    pub fn set(&mut self, kind: LocationKind, path: PathBuf) {
        if kind.is_known_folder() && path.is_absolute() {
            self.0.insert(kind, path);
        }
    }

    pub fn get(&self, kind: LocationKind) -> Option<&Path> {
        self.0.get(&kind).map(PathBuf::as_path)
    }
}

// ----------------------------------------------------------------- System ---

/// Looks up an environment variable by name.
pub type EnvLookup = Box<dyn Fn(&str) -> Option<String>>;
/// Finds the Steam library that holds a game, by app id.
pub type LibraryLookup = Box<dyn Fn(u32) -> Option<PathBuf>>;

/// Everything outside the manifest that finding a location depends on.
/// `System::real()` for the app; tests build one by hand.
pub struct System {
    pub known: KnownFolders,
    /// Reads an environment variable (for `custom` paths).
    pub env_var: EnvLookup,
    /// The Steam library folder that holds a game (for the Steam Workshop).
    pub steam_library: LibraryLookup,
}

impl System {
    pub fn real() -> Self {
        System {
            known: KnownFolders::from_system(),
            env_var: Box::new(|name| std::env::var(name).ok()),
            steam_library: Box::new(steam::find_library),
        }
    }
}

// ----------------------------------------------------------------- Places ---

/// One location, resolved.
#[derive(Clone, Debug)]
struct Place {
    /// `None` for places rebuilt from a receipt (their kind doesn't matter then).
    kind: Option<LocationKind>,
    /// The folder files go in; `None` when it couldn't be found on this PC.
    base: Option<PathBuf>,
    /// The part of `base` that came from the manifest (a subfolder), which is
    /// link-checked again before writing. Empty for chosen/recorded folders.
    tail: Option<RelPath>,
}

/// Where each of a pack's locations is on this PC, by key. Keys compare
/// ignoring case (as Windows does with folder names).
#[derive(Clone, Debug, Default)]
pub struct Places(BTreeMap<String, Place>);

impl Places {
    /// The places for every location `manifest` puts files in.
    ///
    /// `chosen` holds the folders for `game` and `ask` locations (picked by
    /// the player, found by detection, or kept from the last install), and
    /// Prism's instances folder for a `prism_instance` location; one
    /// that's missing is left unresolved, and resolving a file there fails.
    /// The same goes for a known folder or Steam library that isn't on this
    /// PC. Fails only for a link in a manifest-supplied subfolder, or a
    /// custom path whose variable isn't set.
    pub fn for_manifest(manifest: &Manifest, system: &System, chosen: &BTreeMap<String, PathBuf>) -> Result<Self> {
        let mut places = Places::default();
        for (key, location) in manifest.used_locations() {
            let picked = chosen
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, p)| p.clone());
            let place = resolve_location(key, location, system, picked)?;
            places.0.insert(key.to_lowercase(), place);
        }
        Ok(places)
    }

    /// The places an install record holds (no Steam, no manifest needed).
    pub fn recorded(locations: &BTreeMap<String, PathBuf>) -> Self {
        let mut places = Places::default();
        for (key, base) in locations {
            places.0.insert(
                key.to_lowercase(),
                Place {
                    kind: None,
                    base: Some(base.clone()).filter(|b| b.is_absolute()),
                    tail: None,
                },
            );
        }
        places
    }

    /// Add (or replace) a place with a fixed folder. For tests and callers
    /// that already know where things go.
    pub fn with(mut self, key: &str, base: impl Into<PathBuf>) -> Self {
        let base = base.into();
        self.0.insert(
            key.to_lowercase(),
            Place {
                kind: None,
                base: Some(base).filter(|b| b.is_absolute()),
                tail: None,
            },
        );
        self
    }

    /// The folder for `key`, if it was found.
    pub fn base(&self, key: &str) -> Option<&Path> {
        self.0.get(&key.to_lowercase())?.base.as_deref()
    }

    /// Every place that was found, by key (lowercase), for the install record.
    pub fn bases(&self) -> BTreeMap<String, PathBuf> {
        self.0
            .iter()
            .filter_map(|(k, p)| Some((k.clone(), p.base.clone()?)))
            .collect()
    }

    /// Full path for a file. The file doesn't need to exist yet.
    pub fn resolve(&self, key: &str, rel: &RelPath) -> Result<PathBuf> {
        let place = self.0.get(&key.to_lowercase());
        match place.and_then(|p| p.base.as_deref()) {
            Some(base) => resolve_in(base, rel),
            None => Err(missing(key, place.and_then(|p| p.kind))),
        }
    }

    /// Check again that the subfolders the manifest added (the end of each
    /// base) are still not links. Call before writing: `resolve` only checks
    /// the folders *below* a base.
    pub fn recheck(&self) -> Result<()> {
        for place in self.0.values() {
            if let (Some(base), Some(tail)) = (&place.base, &place.tail) {
                check_tail(base, tail)?;
            }
        }
        Ok(())
    }
}

/// Find one location. See `Places::for_manifest`.
fn resolve_location(key: &str, location: &Location, system: &System, picked: Option<PathBuf>) -> Result<Place> {
    let bad = |reason: String| Error::UnsafePath {
        path: key.to_owned(),
        reason,
    };
    let folder = location.folder_path().map_err(bad)?;
    let kind = Some(location.kind);
    let (anchor, tail) = match location.kind {
        // The folder itself is the base; the player chose it (or confirmed it).
        LocationKind::Game | LocationKind::Ask => {
            return Ok(Place {
                kind,
                base: picked.filter(|p| p.is_absolute()),
                tail: None,
            });
        }
        // `chosen` holds Prism's instances folder (found by the client); the
        // manifest's folder (`Banada-<id>`) below it is link-checked like any
        // subfolder, now and before each write.
        LocationKind::PrismInstance => {
            let folder = folder.ok_or_else(|| bad("the Minecraft instance has no folder name".into()))?;
            (picked.filter(|p| p.is_absolute()), Some(folder))
        }
        LocationKind::SteamWorkshop => {
            let app_id = location
                .steam_app_id
                .ok_or_else(|| bad("the Steam Workshop location has no app id".into()))?;
            let mut text = format!("workshop/content/{app_id}");
            if let Some(f) = &folder {
                text.push('/');
                text.push_str(f.as_str());
            }
            let library = (system.steam_library)(app_id).filter(|l| l.is_absolute() && l.is_dir());
            (library.map(|l| l.join("steamapps")), Some(RelPath::new(text).map_err(bad)?))
        }
        LocationKind::Custom => {
            let (start, rest) = parse_custom_path(location.path.as_deref().unwrap_or("")).map_err(bad)?;
            let anchor = match start {
                CustomStart::Drive(letter) => PathBuf::from(format!("{letter}:\\")),
                CustomStart::Var(name) => {
                    let value = (system.env_var)(&name).map(PathBuf::from).filter(|p| p.is_absolute());
                    value.ok_or_else(|| Error::NoFolder { location: key.to_owned() })?
                }
            };
            (Some(anchor), rest)
        }
        kind if kind.is_known_folder() => (system.known.get(kind).map(Path::to_path_buf), folder),
        // `Manifest::validate` refuses unknown kinds; don't guess if one slips through.
        _ => return Err(missing(key, kind)),
    };
    let base = match (anchor, &tail) {
        (Some(anchor), Some(tail)) => Some(resolve_in(&anchor, tail)?),
        (anchor, None) => anchor,
        (None, Some(_)) => None,
    };
    Ok(Place { kind, base, tail })
}

/// The error for a file whose location wasn't found.
fn missing(key: &str, kind: Option<LocationKind>) -> Error {
    match kind {
        Some(LocationKind::Game) => Error::NoGameFolder,
        Some(LocationKind::SteamWorkshop) => Error::NoWorkshopFolder,
        Some(k) if k.is_known_folder() => Error::MissingSystemFolder(k.label()),
        _ => Error::NoFolder {
            location: key.to_owned(),
        },
    }
}

/// `base` + `rel`, refusing a path that passes through a symlink/junction
/// below `base` (`base` itself must already be trusted and absolute).
pub(crate) fn resolve_in(base: &Path, rel: &RelPath) -> Result<PathBuf> {
    if !base.is_absolute() {
        return Err(unsafe_path(rel, "its folder is not a full path"));
    }
    let mut current = base.to_path_buf();
    // Becomes false once we pass the last folder that exists.
    let mut exists = true;

    for part in rel.components() {
        current.push(part);
        if exists {
            match std::fs::symlink_metadata(&current) {
                Ok(meta) if is_redirect(&meta) => {
                    return Err(unsafe_path(rel, "it passes through a link to another folder"));
                }
                Ok(_) => {}
                // Not there yet: everything below is new, nothing to check.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => exists = false,
                // Can't tell (access denied, ...): don't guess.
                Err(e) => return Err(Error::io(&current, e)),
            }
        }
    }

    // Belt and braces: the result must still be under the base.
    if !current.starts_with(base) {
        return Err(unsafe_path(rel, "it points outside its folder"));
    }
    Ok(current)
}

/// Check that the last `sub.components()` folders of `base` (the part the
/// manifest added) are not links. Missing folders are fine.
fn check_tail(base: &Path, sub: &RelPath) -> Result<()> {
    let mut dir = Some(base);
    for _ in sub.components() {
        let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) else { break };
        if std::fs::symlink_metadata(d).is_ok_and(|m| is_redirect(&m)) {
            return Err(unsafe_path(sub, "it passes through a link to another folder"));
        }
        dir = d.parent();
    }
    Ok(())
}

fn unsafe_path(rel: &RelPath, reason: &str) -> Error {
    Error::UnsafePath {
        path: rel.as_str().to_owned(),
        reason: reason.to_owned(),
    }
}

/// True for symlinks and Windows junctions. Rust's `is_symlink` looks at the
/// reparse tag, so harmless reparse points (OneDrive placeholders, dedup
/// files) are not rejected the way a blanket "has a reparse attribute" would.
pub(crate) fn is_redirect(meta: &std::fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Windows paths compare case-insensitively and may end in a separator.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A throwaway folder under the system temp dir, deleted on drop.
    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-test-{name}-{}", std::process::id()));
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

    /// Fake system: known folders under `dir`, `HOME_VAR` set to `dir\home`,
    /// and Steam app 480 in the library `dir\lib`.
    fn system(dir: &Path) -> System {
        let home = dir.join("home").to_string_lossy().into_owned();
        let lib = dir.join("lib");
        System {
            known: KnownFolders::under(dir),
            env_var: Box::new(move |n| (n == "HOME_VAR").then(|| home.clone())),
            steam_library: Box::new(move |id| (id == 480).then(|| lib.clone())),
        }
    }

    /// A manifest with one file in each of the given locations.
    fn manifest(locations: &[(&str, Location)]) -> Manifest {
        let sha = "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4";
        let files: Vec<String> = locations
            .iter()
            .map(|(k, _)| format!(r#"{{"location":"{k}","path":"f.txt","size":1,"sha256":"{sha}"}}"#))
            .collect();
        let locs: BTreeMap<&str, &Location> = locations.iter().map(|(k, l)| (*k, l)).collect();
        let json = format!(
            r#"{{"schema_version":3,"id":"p","game_id":"p","name":"P","version":"1.0.0","locations":{},"files":[{}]}}"#,
            serde_json::to_string(&locs).unwrap(),
            files.join(",")
        );
        Manifest::parse(json.as_bytes()).unwrap()
    }

    fn loc(kind: LocationKind, folder: Option<&str>) -> Location {
        Location {
            folder: folder.map(str::to_owned),
            ..Location::new(kind)
        }
    }

    #[test]
    fn every_kind_resolves_to_the_right_folder() {
        let t = Tmp::new("places");
        fs::create_dir_all(t.0.join("lib")).unwrap();
        let m = manifest(&[
            ("DL", loc(LocationKind::Downloads, None)),
            ("Cfg", loc(LocationKind::AppData, Some("Foo/Bar"))),
            ("GAME", loc(LocationKind::Game, None)),
            ("Tool", loc(LocationKind::Ask, None)),
            ("Saves", Location { path: Some("%HOME_VAR%/Saved Games/X".into()), ..Location::new(LocationKind::Custom) }),
            ("Drive", Location { path: Some(r"Q:\Games".into()), ..Location::new(LocationKind::Custom) }),
            ("WS", Location { steam_app_id: Some(480), ..loc(LocationKind::SteamWorkshop, Some("123")) }),
        ]);
        let chosen = BTreeMap::from([("tool".to_owned(), t.0.join("picked"))]);
        let p = Places::for_manifest(&m, &system(&t.0), &chosen).unwrap();
        let f = RelPath::new("f.txt").unwrap();
        assert_eq!(p.resolve("DL", &f).unwrap(), t.0.join("downloads").join("f.txt"));
        assert_eq!(p.base("cfg").unwrap(), t.0.join("appdata").join("Foo").join("Bar"));
        // Chosen folders, matched ignoring case.
        assert_eq!(p.base("Tool").unwrap(), t.0.join("picked"));
        assert_eq!(p.base("Saves").unwrap(), t.0.join("home").join("Saved Games").join("X"));
        assert_eq!(p.base("Drive").unwrap(), Path::new(r"Q:\Games"));
        assert_eq!(p.base("WS").unwrap(), t.0.join("lib").join("steamapps").join("workshop").join("content").join("480").join("123"));
        p.recheck().unwrap();
        // Nothing picked for the game: resolving there fails with a clear error.
        assert!(matches!(p.resolve("GAME", &f), Err(Error::NoGameFolder)));
        assert!(matches!(p.resolve("Nope", &f), Err(Error::NoFolder { .. })));
        // The record keeps exactly the found folders.
        let bases = p.bases();
        assert_eq!(bases.len(), 6);
        let again = Places::recorded(&bases);
        assert_eq!(again.base("CFG"), p.base("Cfg"));
    }

    #[test]
    fn missing_things_are_reported_per_kind() {
        let t = Tmp::new("places-missing");
        let m = manifest(&[
            ("WS", Location { steam_app_id: Some(999), ..loc(LocationKind::SteamWorkshop, None) }),
            ("C", Location { path: Some("%NOT_SET%/x".into()), ..Location::new(LocationKind::Custom) }),
        ]);
        let err = Places::for_manifest(&m, &system(&t.0), &BTreeMap::new()).unwrap_err();
        assert!(matches!(err, Error::NoFolder { ref location } if location == "C"), "{err}");

        let m = manifest(&[("WS", Location { steam_app_id: Some(999), ..loc(LocationKind::SteamWorkshop, None) })]);
        let p = Places::for_manifest(&m, &system(&t.0), &BTreeMap::new()).unwrap();
        let err = p.resolve("WS", &RelPath::new("a").unwrap()).unwrap_err();
        assert!(matches!(err, Error::NoWorkshopFolder), "{err}");

        let mut sys = system(&t.0);
        sys.known = KnownFolders::default();
        let m = manifest(&[("D", loc(LocationKind::Downloads, None))]);
        let p = Places::for_manifest(&m, &sys, &BTreeMap::new()).unwrap();
        assert!(matches!(p.resolve("D", &RelPath::new("a").unwrap()), Err(Error::MissingSystemFolder("Downloads"))));
    }

    fn junction(link: &Path, target: &Path) {
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink failed");
    }

    #[cfg(windows)]
    #[test]
    fn rejects_junction_in_a_subfolder_and_on_recheck() {
        let t = Tmp::new("places-junction");
        let outside = t.0.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(t.0.join("appdata")).unwrap();
        let m = manifest(&[("Cfg", loc(LocationKind::AppData, Some("Foo")))]);
        // Built while everything is fine...
        let p = Places::for_manifest(&m, &system(&t.0), &BTreeMap::new()).unwrap();
        // ...then the subfolder becomes a junction.
        junction(&t.0.join("appdata").join("Foo"), &outside);
        let err = Places::for_manifest(&m, &system(&t.0), &BTreeMap::new()).unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
        assert!(matches!(p.recheck(), Err(Error::UnsafePath { .. })));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_junction_in_path() {
        let t = Tmp::new("junction");
        let game = t.0.join("game");
        let outside = t.0.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&game).unwrap();
        junction(&game.join("link"), &outside);
        let p = Places::default().with("GAME", &game);
        let err = p.resolve("GAME", &RelPath::new("link/evil.txt").unwrap()).unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }));
        // A relative folder is never used.
        let rel = Places::default().with("X", "relative");
        assert!(rel.resolve("X", &RelPath::new("a").unwrap()).is_err());
    }

    #[test]
    fn same_path_ignores_case_and_trailing_slashes() {
        assert!(same_path(Path::new(r"C:\Games\Foo\"), Path::new("c:/games/foo")));
        assert!(!same_path(Path::new(r"C:\Games\Foo"), Path::new(r"C:\Games\Bar")));
    }
}

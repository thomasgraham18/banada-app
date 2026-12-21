//! Finding a Steam game's install folder.
//!
//! Steps: registry -> Steam folder -> `libraryfolders.vdf` (every library
//! location) -> `appmanifest_<appid>.acf` in each library -> `installdir`.
//!
//! Anything that goes wrong (Steam missing, unreadable file, odd format) just
//! means "not found": the UI then falls back to asking the user to pick the
//! folder, so there's no error to show.

use std::path::{Path, PathBuf};

use super::vdf;
use crate::manifest::RelPath;

/// Where Steam is installed, from the registry.
#[cfg(windows)]
pub fn steam_path() -> Option<PathBuf> {
    use winreg::{enums::*, RegKey};

    // Per-user key first (it's what Steam itself keeps up to date), then the
    // machine-wide 32-bit-view key as a fallback.
    let candidates = [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
    ];
    candidates.into_iter().find_map(|(hive, key, value)| {
        let path: String = RegKey::predef(hive).open_subkey(key).ok()?.get_value(value).ok()?;
        let path = PathBuf::from(path);
        path.is_dir().then_some(path)
    })
}

#[cfg(not(windows))]
pub fn steam_path() -> Option<PathBuf> {
    None
}

/// Find the game folder for `appid`, using the registry to locate Steam.
pub fn find_game(appid: u32) -> Option<PathBuf> {
    find_game_in(&steam_path()?, appid)
}

/// Same, but with an explicit Steam folder (so tests don't need the registry).
pub fn find_game_in(steam_root: &Path, appid: u32) -> Option<PathBuf> {
    for library in library_paths(steam_root) {
        let steamapps = library.join("steamapps");
        let acf = steamapps.join(format!("appmanifest_{appid}.acf"));
        let Ok(text) = std::fs::read_to_string(&acf) else {
            continue; // this game isn't in this library
        };
        let Some(installdir) = install_dir_from_acf(&text) else {
            continue;
        };
        let dir = steamapps.join("common").join(installdir);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}

/// The Steam library that holds the game with `appid` (the folder that
/// contains `steamapps\appmanifest_<appid>.acf`), using the registry to
/// locate Steam. Its Workshop content is in `steamapps\workshop\content\<appid>`.
pub fn find_library(appid: u32) -> Option<PathBuf> {
    find_library_in(&steam_path()?, appid)
}

/// Same, but with an explicit Steam folder (so tests don't need the registry).
pub fn find_library_in(steam_root: &Path, appid: u32) -> Option<PathBuf> {
    library_paths(steam_root).into_iter().find(|library| {
        let steamapps = library.join("steamapps");
        // A full path only: a relative one would mean "the current folder".
        library.is_absolute() && steamapps.join(format!("appmanifest_{appid}.acf")).is_file()
    })
}

/// Fallback when there's no app id (or no appmanifest for it): look for
/// `steamapps\common\<folder>` in every library and accept the first one
/// that exists (and contains `verify_file`, if there is one).
pub fn find_folder_in(steam_root: &Path, folder: &RelPath, verify_file: Option<&RelPath>) -> Option<PathBuf> {
    library_paths(steam_root).into_iter().find_map(|library| {
        // Both are RelPaths, so joining them can't escape the library.
        let dir = library.join("steamapps").join("common").join(folder.as_str());
        let ok = match verify_file {
            Some(v) => dir.join(v.as_str()).is_file(),
            None => dir.is_dir(),
        };
        (ok && library.is_absolute()).then_some(dir)
    })
}

/// Every game installed in any library: its folder and its name.
pub fn installed_games_in(steam_root: &Path) -> Vec<(PathBuf, String)> {
    let mut games = Vec::new();
    for library in library_paths(steam_root) {
        // A full path only, as in `find_library_in`.
        if !library.is_absolute() {
            continue;
        }
        let steamapps = library.join("steamapps");
        for file in std::fs::read_dir(&steamapps).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file.path()) else { continue };
            if let (Some(dir), Some(name)) = (install_dir_from_acf(&text), name_from_acf(&text)) {
                games.push((steamapps.join("common").join(dir), name));
            }
        }
    }
    games
}

fn name_from_acf(text: &str) -> Option<String> {
    let acf = vdf::parse(text)?;
    let name = acf.get("AppState")?.get("name")?.as_str()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Every Steam library folder. The Steam folder itself is always one, even
/// if `libraryfolders.vdf` is missing or unreadable.
fn library_paths(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(vdf_path) {
        for p in library_paths_from_vdf(&text) {
            if !libs.contains(&p) {
                libs.push(p);
            }
        }
    }
    libs
}

fn library_paths_from_vdf(text: &str) -> Vec<PathBuf> {
    let Some(root) = vdf::parse(text) else {
        return Vec::new();
    };
    let Some(folders) = root.get("libraryfolders") else {
        return Vec::new();
    };
    folders
        .children()
        .filter_map(|f| Some(PathBuf::from(f.get("path")?.as_str()?)))
        .collect()
}

/// Pull `installdir` out of an appmanifest, rejecting anything that isn't a
/// plain folder name (a corrupt or hostile file must not point elsewhere).
fn install_dir_from_acf(text: &str) -> Option<String> {
    let acf = vdf::parse(text)?;
    let dir = acf.get("AppState")?.get("installdir")?.as_str()?;
    let plain = !dir.is_empty()
        && dir != "."
        && dir != ".."
        && !dir.contains(['/', '\\', ':']);
    plain.then(|| dir.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn installdir_must_be_a_plain_name() {
        let ok = r#""AppState" { "appid" "480" "installdir" "Spacewar" }"#;
        assert_eq!(install_dir_from_acf(ok).as_deref(), Some("Spacewar"));
        for bad in ["..", "a/b", "C:\\x", "..\\..\\x", ""] {
            let acf = format!(r#""AppState" {{ "installdir" "{}" }}"#, bad.replace('\\', "\\\\"));
            assert_eq!(install_dir_from_acf(&acf), None, "{bad:?}");
        }
    }

    #[test]
    fn finds_game_in_second_library() {
        let base = std::env::temp_dir().join(format!("banada-test-steam-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let steam = base.join("Steam");
        let lib2 = base.join("Games");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(lib2.join("steamapps").join("common").join("Spacewar")).unwrap();

        let esc = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps").join("libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "0" {{ "path" "{}" }} "1" {{ "path" "{}" }} }}"#,
                esc(&steam),
                esc(&lib2)
            ),
        )
        .unwrap();
        fs::write(
            lib2.join("steamapps").join("appmanifest_480.acf"),
            r#""AppState" { "appid" "480" "installdir" "Spacewar" }"#,
        )
        .unwrap();

        let found = find_game_in(&steam, 480).unwrap();
        assert_eq!(found, lib2.join("steamapps").join("common").join("Spacewar"));
        assert_eq!(find_game_in(&steam, 999), None);
        // The Workshop lives in the library that holds the game.
        assert_eq!(find_library_in(&steam, 480), Some(lib2.clone()));
        assert_eq!(find_library_in(&steam, 999), None);
        // Listed by name, for Discord's "Playing ...".
        assert!(installed_games_in(&steam).is_empty(), "no name, no listing");
        fs::write(
            lib2.join("steamapps").join("appmanifest_480.acf"),
            r#""AppState" { "appid" "480" "name" "Spacewar!" "installdir" "Spacewar" }"#,
        )
        .unwrap();
        assert_eq!(installed_games_in(&steam), [(found, "Spacewar!".to_owned())]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn target_falls_back_to_common_folder_with_verify_file() {
        use crate::{
            detect::detect_game_in,
            manifest::{Location, LocationKind},
        };
        let base = std::env::temp_dir().join(format!("banada-test-steamdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let steam = base.join("Steam");
        let lib2 = base.join("Games");
        let game = lib2.join("steamapps").join("common").join("My Game");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(&game).unwrap();
        let esc = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps").join("libraryfolders.vdf"),
            format!(r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#, esc(&lib2)),
        )
        .unwrap();

        let mut location = Location {
            folder: Some("My Game".into()),
            verify_file: Some(RelPath::new("bin/Game.exe").unwrap()),
            ..Location::new(LocationKind::Game)
        };
        // The folder is there but the verify file isn't: not accepted.
        assert_eq!(detect_game_in(&steam, &location), None);
        fs::create_dir_all(game.join("bin")).unwrap();
        fs::write(game.join("bin").join("Game.exe"), b"x").unwrap();
        assert_eq!(detect_game_in(&steam, &location), Some(game.clone()));
        // An app id with no appmanifest still falls back to the folder.
        location.steam_app_id = Some(480);
        assert_eq!(detect_game_in(&steam, &location), Some(game.clone()));
        // No verify file: the folder alone is enough.
        location.verify_file = None;
        fs::remove_dir_all(game.join("bin")).unwrap();
        assert_eq!(detect_game_in(&steam, &location), Some(game.clone()));
        // No folder and no appmanifest: nothing found.
        location.folder = None;
        assert_eq!(detect_game_in(&steam, &location), None);
        let _ = fs::remove_dir_all(&base);
    }

    /// Prints what this machine's Steam says; run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_steam_smoke_test() {
        println!("steam path: {:?}", steam_path());
        println!("Spacewar (480): {:?}", find_game(480));
        println!("library holding 480: {:?}", find_library(480));
    }
}

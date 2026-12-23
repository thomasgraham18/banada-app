//! Finding game folders and checking folders the player picks.

pub mod prism;
pub mod playtime;
pub mod running;
pub mod steam;
mod vdf;

use std::path::{Path, PathBuf};

use crate::manifest::{Location, LocationKind};

/// Find the folder for a `game` location through Steam. `None` for other
/// kinds, or when Steam doesn't know the game (the player then picks it).
///
/// Order: the app id's appmanifest, then `steamapps\common\<folder>` in
/// every library. With a `verify_file`, a folder is only returned if that
/// file is in it; without one, finding the folder is enough.
/// GOG and Epic detection would slot in here.
pub fn detect_game(location: &Location) -> Option<PathBuf> {
    detect_game_in(&steam::steam_path()?, location)
}

/// `detect_game` with an explicit Steam folder (tests use a fake one).
pub fn detect_game_in(steam_root: &Path, location: &Location) -> Option<PathBuf> {
    if location.kind != LocationKind::Game {
        return None;
    }
    let by_app_id = location
        .steam_app_id
        .and_then(|id| steam::find_game_in(steam_root, id))
        .filter(|dir| has_verify_file(location, dir));
    by_app_id.or_else(|| {
        let folder = location.folder_path().ok()??;
        steam::find_folder_in(steam_root, &folder, location.verify_file.as_ref())
    })
}

/// Is `dir` a real, full-path folder? (An empty or relative path would mean
/// "the current folder".)
pub fn is_usable_folder(dir: &Path) -> bool {
    dir.is_absolute() && dir.is_dir()
}

/// Does `dir` hold the location's verify file? True when it has none.
pub fn has_verify_file(location: &Location, dir: &Path) -> bool {
    match &location.verify_file {
        // `verify_file` is a RelPath, so joining it can't escape `dir`.
        Some(v) => dir.is_absolute() && dir.join(v.as_str()).is_file(),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::RelPath;

    #[test]
    fn verify_file_is_optional() {
        let dir = std::env::temp_dir().join(format!("banada-test-detect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut loc = Location::new(LocationKind::Ask);
        assert!(has_verify_file(&loc, &dir) && is_usable_folder(&dir));
        loc.verify_file = Some(RelPath::new("Game.exe").unwrap());
        assert!(!has_verify_file(&loc, &dir));
        std::fs::write(dir.join("Game.exe"), b"x").unwrap();
        assert!(has_verify_file(&loc, &dir));
        assert!(!is_usable_folder(Path::new("relative")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

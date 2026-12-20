//! The facts behind the admin tool's Health page: are the signing keys there
//! and the ones the app trusts, which app version is out, and which version
//! each friend runs. Plain functions over files, so they can be tested.

use std::path::{Path, PathBuf};

use crate::release::read_key;

/// One signing key on this PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyState {
    pub path: PathBuf,
    pub present: bool,
    /// Its public key is the one built into Banada (`None`: not readable).
    pub matches_app: Option<bool>,
}

/// Look at the key at `path` and compare it with `app_public_key`, the hex
/// public key built into the app (`client/*_pubkey.txt`).
pub fn key_state(path: &Path, app_public_key: &str) -> KeyState {
    let present = path.is_file();
    let matches_app = present.then(|| read_key(path).ok()).flatten().map(|key| {
        banada_core::update::to_hex(key.verifying_key().as_bytes()).eq_ignore_ascii_case(app_public_key.trim())
    });
    KeyState { path: path.to_owned(), present, matches_app }
}

/// The release key: `%USERPROFILE%\.banada\release-key`.
pub fn release_key_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".banada").join("release-key"))
}

/// The app version in the site's update feed (`app/latest.json`), if any.
pub fn latest_released(site: &Path) -> Option<String> {
    let bytes = std::fs::read(site.join("app").join("latest.json")).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("version")?.as_str().map(str::to_owned)
}

/// The workspace version in a root `Cargo.toml` (`[workspace.package]`).
pub fn cargo_version(cargo_toml: &str) -> Option<String> {
    cargo_toml.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("version")?.trim_start().strip_prefix('=')?;
        Some(rest.trim().trim_matches('"').to_owned())
    })
}

/// Is `version` older than `latest`? Unknown or odd versions count as
/// not older (nothing to warn about).
pub fn is_behind(version: &str, latest: &str) -> bool {
    banada_core::update::is_newer(latest, version).unwrap_or(false)
}

/// The repository a release can be built from: the first folder at or above
/// `start` with `scripts/release.ps1` and a `Cargo.toml`. The admin GUI runs
/// from `<repo>\target\release`, so this finds its own checkout.
pub fn find_repo(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join("scripts").join("release.ps1").is_file() && dir.join("Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

/// The repository for the admin tool at `exe`: the one it runs inside
/// ([`find_repo`]), or, for an installed copy, the one its installer named in
/// `repo.txt` beside the exe (if that folder is still a repository).
pub fn repo_for_exe(exe: &Path) -> Option<PathBuf> {
    find_repo(exe).or_else(|| {
        let named = std::fs::read_to_string(exe.parent()?.join("repo.txt")).ok()?;
        let named = PathBuf::from(named.trim());
        (find_repo(&named).as_deref() == Some(named.as_path())).then_some(named)
    })
}

/// Is the admin tool at `exe` an installed copy (not a build inside a
/// repository)?
pub fn is_installed_copy(exe: &Path) -> bool {
    find_repo(exe).is_none()
}

/// Banada Admin's installer for `version`, which `release.ps1` leaves in the
/// repository (never on the site).
pub fn admin_installer(repo: &Path, version: &str) -> PathBuf {
    repo.join("target").join("admin-gui").join(version).join(format!("banada-admin-{version}-setup.exe"))
}

/// Whole days between two times in seconds (0 if `then` is later).
pub fn days_between(then: u64, now: u64) -> u64 {
    now.saturating_sub(then) / 86_400
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn keys_are_checked_against_the_apps_public_key() {
        let dir = std::env::temp_dir().join(format!("banada-health-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("content-key");
        let public = crate::keygen(&path).unwrap();
        assert_eq!(key_state(&path, &format!("{public}\n")).matches_app, Some(true));
        assert_eq!(key_state(&path, &"0".repeat(64)).matches_app, Some(false));
        let missing = key_state(&dir.join("nope"), &public);
        assert!(!missing.present && missing.matches_app.is_none());
        fs::write(dir.join("bad"), "not a key").unwrap();
        assert_eq!(key_state(&dir.join("bad"), &public).matches_app, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn versions() {
        assert_eq!(cargo_version("[workspace.package]\nversion = \"0.6.0\"\nedition = \"2021\"").as_deref(), Some("0.6.0"));
        assert!(is_behind("0.5.0", "0.6.0"));
        assert!(!is_behind("0.6.0", "0.6.0"));
        assert!(!is_behind("weird", "0.6.0"));
        assert_eq!(days_between(0, 86_400 * 3 + 5), 3);
        assert_eq!(days_between(10, 5), 0);
    }

    #[test]
    fn the_repo_is_found_above_the_exe() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(find_repo(&root.join("target").join("release")).as_deref(), Some(root));
    }

    #[test]
    fn an_installed_copy_finds_the_repo_through_repo_txt() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let dir = std::env::temp_dir().join(format!("banada-health-repo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("banada-admin-gui.exe");
        assert!(is_installed_copy(&exe));
        assert_eq!(repo_for_exe(&exe), None);
        fs::write(dir.join("repo.txt"), format!("{}\r\n", root.display())).unwrap();
        assert_eq!(repo_for_exe(&exe).as_deref(), Some(root));
        // A folder that isn't a repository (any more) is ignored.
        fs::write(dir.join("repo.txt"), dir.display().to_string()).unwrap();
        assert_eq!(repo_for_exe(&exe), None);
        assert!(!is_installed_copy(&root.join("target").join("release").join("banada-admin-gui.exe")));
        assert!(admin_installer(root, "1.2.3").ends_with("target/admin-gui/1.2.3/banada-admin-1.2.3-setup.exe"));
        let _ = fs::remove_dir_all(&dir);
    }
}

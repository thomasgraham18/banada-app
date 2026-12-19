//! Where Banada keeps its own files (receipts, backups, settings, logs,
//! downloaded updates). Every piece of code that touches the data folder
//! gets it from an `AppDirs`, so installed and portable copies differ in
//! exactly one place.
//!
//! - **Installed** (by the installer, which leaves `unins000.exe` next to
//!   the exe): `%LOCALAPPDATA%\BanadaMods`.
//! - **Loose**: a bare `banada.exe` somewhere (an early copy sent by hand).
//!   Same data folder as installed; updating runs the installer normally so
//!   the player ends up with a proper install.
//! - **Portable**: a file named `portable.txt` sits next to `banada.exe`;
//!   data then lives in `<exe folder>\data`, so the whole app moves with
//!   its folder (a USB stick, say). Portable copies never replace
//!   themselves; they only download the new version for the player.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Folder name under %LOCALAPPDATA%. Renaming it would orphan every
/// existing install's receipts: treat a change as breaking.
pub const APP_NAME: &str = "BanadaMods";

/// The marker file that makes a copy portable.
pub const PORTABLE_MARKER: &str = "portable.txt";
/// Inno Setup's uninstaller: its presence means the installer put us here.
pub const INSTALLED_MARKER: &str = "unins000.exe";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Installed,
    Portable,
    Loose,
}

#[derive(Clone, Debug)]
pub struct AppDirs {
    mode: Mode,
    data: PathBuf,
}

impl AppDirs {
    /// Work out the folders for the running exe.
    pub fn detect() -> Result<AppDirs> {
        let exe = std::env::current_exe().map_err(|e| Error::io(Path::new("banada.exe"), e))?;
        Self::for_exe(&exe, dirs::data_local_dir())
    }

    /// The folders for an exe at `exe`, given `%LOCALAPPDATA%` (split out
    /// so tests don't depend on the real machine).
    pub fn for_exe(exe: &Path, local_app_data: Option<PathBuf>) -> Result<AppDirs> {
        if let Some(dir) = exe.parent() {
            if dir.join(PORTABLE_MARKER).is_file() {
                return Ok(AppDirs {
                    mode: Mode::Portable,
                    data: dir.join("data"),
                });
            }
        }
        let installed = exe.parent().is_some_and(|dir| dir.join(INSTALLED_MARKER).is_file());
        let local = local_app_data.ok_or(Error::MissingSystemFolder("Local AppData"))?;
        Ok(AppDirs {
            mode: if installed { Mode::Installed } else { Mode::Loose },
            data: local.join(APP_NAME),
        })
    }

    /// Folders rooted at `data` (tests, tools).
    pub fn at(mode: Mode, data: PathBuf) -> AppDirs {
        AppDirs { mode, data }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Receipts, backups, settings: see `receipt` for the layout.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// `banada.log` and its one older copy.
    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Downloaded app updates waiting to be checked and run.
    pub fn updates(&self) -> PathBuf {
        self.data.join("tmp").join("app-update")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_uses_local_app_data() {
        let tmp = std::env::temp_dir().join(format!("banada-appdirs-{}-a", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let dirs = AppDirs::for_exe(&tmp.join("banada.exe"), Some(PathBuf::from(r"C:\L"))).unwrap();
        assert_eq!(dirs.mode(), Mode::Loose);
        std::fs::write(tmp.join(INSTALLED_MARKER), "").unwrap();
        let dirs = AppDirs::for_exe(&tmp.join("banada.exe"), Some(PathBuf::from(r"C:\L"))).unwrap();
        assert_eq!(dirs.mode(), Mode::Installed);
        assert_eq!(dirs.data(), Path::new(r"C:\L\BanadaMods"));
        assert_eq!(dirs.logs(), Path::new(r"C:\L\BanadaMods\logs"));
        assert!(AppDirs::for_exe(&tmp.join("banada.exe"), None).is_err());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn marker_makes_it_portable() {
        let tmp = std::env::temp_dir().join(format!("banada-appdirs-{}-b", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join(PORTABLE_MARKER), "").unwrap();
        let dirs = AppDirs::for_exe(&tmp.join("banada.exe"), None).unwrap();
        assert_eq!(dirs.mode(), Mode::Portable);
        assert_eq!(dirs.data(), tmp.join("data"));
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}

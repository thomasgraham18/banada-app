//! The app's folders for this run (installed or portable), worked out once
//! at startup. Everything that touches the data folder asks here.

use std::{path::PathBuf, sync::OnceLock};

use banada_core::{
    appdirs::{AppDirs, Mode},
    Error,
};

static DIRS: OnceLock<Option<AppDirs>> = OnceLock::new();

/// Work out the folders. Called first thing in `main`; later calls reuse it.
pub fn init() -> Option<&'static AppDirs> {
    // A pretend friend's folder stands for everything, portable: it never
    // replaces itself either.
    DIRS.get_or_init(|| super::pretend::folder().map(|f| AppDirs::at(Mode::Portable, f.to_path_buf())).or_else(detect)).as_ref()
}

#[cfg(not(feature = "ui-testing"))]
fn detect() -> Option<AppDirs> {
    AppDirs::detect().ok()
}

/// A UI-testing build has only its scratch folder, never the real one. As a
/// portable copy, it never replaces itself either.
#[cfg(feature = "ui-testing")]
fn detect() -> Option<AppDirs> {
    // Unit tests don't go through `main`, so keep the usual folders there.
    if cfg!(test) {
        return AppDirs::detect().ok();
    }
    crate::ui_testing::dir().map(|dir| AppDirs::at(Mode::Portable, dir.clone()))
}

/// The folders this exe would use, without settling on them (`playtest`
/// looks before it picks).
pub fn detected() -> Option<AppDirs> {
    detect()
}

/// Use these folders for this run instead. Before `init`.
pub fn use_folders(dirs: AppDirs) {
    let _ = DIRS.set(Some(dirs));
}

/// The folders, if they could be worked out.
pub fn get() -> Option<&'static AppDirs> {
    init()
}

/// The data folder (receipts, backups, settings).
pub fn data_dir() -> Result<PathBuf, Error> {
    get()
        .map(|d| d.data().to_path_buf())
        .ok_or(Error::MissingSystemFolder("Local AppData"))
}

/// Is this a bare exe the installer didn't put there?
pub fn is_loose() -> bool {
    get().is_some_and(|d| d.mode() == Mode::Loose)
}

/// Is this a portable copy (data next to the exe, no self-update)?
pub fn is_portable() -> bool {
    get().is_some_and(|d| d.mode() == Mode::Portable)
}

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
    DIRS.get_or_init(|| AppDirs::detect().ok()).as_ref()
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

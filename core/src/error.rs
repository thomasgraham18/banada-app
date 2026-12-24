//! One error type for the whole core library.
//!
//! Technical details live in the variants (for logs and debugging); the UI
//! should only ever show `user_message()`.

use std::path::{Path, PathBuf};

/// What a player is told when the server's content isn't validly signed.
/// (Kept as one text so the app can tell this apart from "offline".)
pub const CONTENT_REJECTED: &str = "The mod list from the server isn't signed by the person who \
     runs it, was changed on the way, or is older than one this PC already had, so Banada didn't \
     use it and nothing was changed. Please tell the person who runs the server.";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The manifest (or games list) isn't valid JSON or has the wrong shape.
    #[error("could not parse {what}: {source}")]
    Parse {
        what: &'static str,
        source: serde_json::Error,
    },

    /// The data parsed but breaks a rule (bad path, duplicate files, ...).
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),

    /// A path would land somewhere it shouldn't (outside its root, or through
    /// a symlink/junction).
    #[error("unsafe path `{path}`: {reason}")]
    UnsafePath { path: String, reason: String },

    /// A standard folder (Documents, AppData, ...) couldn't be located.
    #[error("could not locate the {0} folder")]
    MissingSystemFolder(&'static str),

    /// A file goes in the game folder, but no game folder was given (the
    /// pack was set up as not needing one, or a caller forgot to pass it).
    #[error("no game folder for a file in a game location")]
    NoGameFolder,

    /// A file goes in a location that couldn't be found: the player didn't
    /// pick a folder for it, or a custom path uses a variable this PC lacks.
    #[error("no folder for location `{location}`")]
    NoFolder { location: String },

    /// Two of the pack's files would end up as the same file (two locations
    /// are the same folder, or one is inside the other).
    #[error("two files of the pack would be written to the same place")]
    Overlap,

    /// A file goes in the Steam Workshop folder, but it couldn't be found:
    /// Steam, or the game in a Steam library, isn't on this PC.
    #[error("no Steam Workshop folder for a file in a Steam Workshop location")]
    NoWorkshopFolder,

    /// A target's verify file is missing, so the folder the pack expects
    /// isn't on this PC. `place` is plain English, e.g. "the Foo folder in
    /// your AppData folder".
    #[error("target not found: {place}")]
    TargetNotFound { place: String },

    /// The file uses a newer format than this build understands.
    #[error("{what} uses format version {found}, but this app only understands up to {supported}")]
    UnsupportedVersion {
        what: &'static str,
        found: u32,
        supported: u32,
    },

    /// Windows refused access. Kept separate because the fix (running as
    /// administrator) differs from other I/O problems.
    #[error("permission denied: {}", path.display())]
    PermissionDenied { path: PathBuf },

    /// Windows refused access partway through an update, after which the
    /// whole install was undone: the old version isn't there to fall back on.
    #[error("permission denied during an update, which was undone: {}", path.display())]
    UpdateUndone { path: PathBuf },

    /// Another program (usually the game) has the file open.
    #[error("file in use: {}", path.display())]
    FileInUse { path: PathBuf },

    /// Any other file-system problem, with the path it happened on.
    #[error("file problem at {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("network problem fetching {url}: {message}")]
    Network { url: String, message: String },

    #[error("{what} is damaged: expected hash {expected}, got {actual}")]
    HashMismatch {
        what: String,
        expected: String,
        actual: String,
    },

    #[error("{what} has the wrong size: expected {expected} bytes, got {actual}")]
    SizeMismatch {
        what: String,
        expected: u64,
        actual: u64,
    },

    /// The user pressed cancel.
    #[error("cancelled")]
    Cancelled,

    /// The app-update information failed a safety check (bad signature,
    /// odd file names, not a version). Nothing is downloaded or run.
    #[error("update rejected: {0}")]
    UpdateRejected(String),

    /// The pack list or a pack's manifest isn't signed with the owner's
    /// content key (or was changed). Nothing is used or installed.
    #[error("content rejected: {0}")]
    ContentRejected(String),

    /// The site answered 403: access control is on and this install's id
    /// isn't approved (yet, or any more).
    #[error("this PC isn't approved on the site")]
    NotApproved,

    /// Prism Launcher's installer couldn't be found or failed a check
    /// (no checksum on its download page, an odd name or address).
    #[error("Prism Launcher setup: {0}")]
    PrismSetup(String),

    /// WinUtil's script couldn't be fetched, checked or read.
    #[error("WinUtil: {0}")]
    WinUtil(String),

    /// The install record on disk is unreadable or inconsistent.
    #[error("install record problem: {0}")]
    Receipt(String),
}

impl Error {
    /// Wrap an `io::Error`, sorting out the cases the UI cares about.
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        let path = path.to_path_buf();
        match (source.kind(), source.raw_os_error()) {
            (std::io::ErrorKind::PermissionDenied, _) => Error::PermissionDenied { path },
            // Windows: 32 = sharing violation, 33 = lock violation.
            (_, Some(32 | 33)) => Error::FileInUse { path },
            _ => Error::Io { path, source },
        }
    }

    /// Plain-English text that is safe to show to non-technical users.
    pub fn user_message(&self) -> String {
        match self {
            Error::UnsupportedVersion { .. } => {
                "This needs a newer version of Banada. Update Banada (Settings, Check now), then try again."
                    .into()
            }
            Error::UnsafePath { .. } => "This mod tried to write to a place it shouldn't, \
                 so Banada stopped. Please tell the person who runs the server."
                .into(),
            Error::MissingSystemFolder(name) => {
                format!("Banada couldn't find your {name} folder, so it can't continue.")
            }
            Error::NoGameFolder => "Banada doesn't know where the game is, so nothing \
                 was changed. Please try again and pick the game folder."
                .into(),
            Error::NoFolder { location } => format!(
                "Banada doesn't know where to put this mod's \"{location}\" files, so nothing was changed. Please try again and pick the folder."
            ),
            Error::Overlap => "Two parts of this mod would be put in the same place, so nothing \
                 was changed. If you picked folders, pick a different folder for each one."
                .into(),
            Error::NoWorkshopFolder => "Couldn't find the Steam Workshop folder for this game. \
                 Is it installed through Steam? Nothing was changed."
                .into(),
            Error::TargetNotFound { place } => format!(
                "Couldn't find {place} on this PC, so nothing was changed. If it belongs to a \
                 game or program, start that once first, then try again."
            ),
            Error::PermissionDenied { .. } => "Windows wouldn't let Banada change these files, so nothing \
                 was changed. Close the game and try again. If it still fails, the folder may be \
                 protected (such as Program Files): please tell the person who runs the server."
                .into(),
            Error::UpdateUndone { .. } => "Windows wouldn't let Banada change these files partway \
                 through the update, so the old version isn't working any more. Close the game, \
                 then install it again. If it still fails, the folder may be protected: please \
                 tell the person who runs the server."
                .into(),
            Error::FileInUse { .. } => {
                "A file is being used by another program. Close the game (and anything else \
                 using it) and try again."
                    .into()
            }
            Error::Io { .. } => "Something went wrong while copying files. Make sure you have \
                 enough free disk space, then try again."
                .into(),
            Error::Network { .. } => "Banada couldn't reach the server. Check your internet \
                 connection and try again. If it still fails, the server may be off for now."
                .into(),
            Error::HashMismatch { .. } | Error::SizeMismatch { .. } => {
                "A downloaded file arrived damaged. Nothing was changed. Please try again.".into()
            }
            Error::Cancelled => "Cancelled. Nothing was changed.".into(),
            Error::UpdateRejected(_) => "The update information from the server didn't pass \
                 Banada's safety check, so it was ignored and nothing was changed. Please tell \
                 the person who runs the server."
                .into(),
            Error::ContentRejected(_) => CONTENT_REJECTED.into(),
            Error::NotApproved => "This PC isn't approved to get packs yet. Open Settings, copy \
                 this PC's code and send it to the person who runs the server. Once they approve \
                 it, press Refresh."
                .into(),
            Error::PrismSetup(_) => "Couldn't get Prism Launcher's installer from its official \
                 download page, so nothing was run. You can install it yourself from \
                 prismlauncher.org, then press Refresh."
                .into(),
            Error::WinUtil(_) => "Couldn't use WinUtil from its GitHub page, so nothing \
                 was run. Please try again later."
                .into(),
            Error::Receipt(_) => "Banada's record of this install is damaged. Please tell \
                 the person who runs the server."
                .into(),
            Error::Parse { .. } | Error::InvalidManifest(_) => {
                "The mod list from the server looks broken. Please tell the person who runs the server."
                    .into()
            }
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

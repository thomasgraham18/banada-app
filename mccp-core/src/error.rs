//! Errors for the server tools. They are read by the person running the
//! server, so they can name files and say exactly what to fix.

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Something about the server folder needs fixing, or an action was refused.
    #[error("{0}")]
    Invalid(String),

    #[error("file problem at {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("could not read {what}: {source}")]
    Json {
        what: String,
        source: serde_json::Error,
    },
}

impl Error {
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        Error::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

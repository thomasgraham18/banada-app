//! Errors for the admin tools. Unlike the client's, these are read by the
//! person running the server, so they can name files and say exactly what to fix.

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    /// Something about the mock directory or site needs fixing.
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

    #[error(transparent)]
    Core(#[from] banada_core::Error),

    /// From the Minecraft server tools (`mccp_core`).
    #[error(transparent)]
    Server(#[from] mccp_core::Error),
}

impl AdminError {
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        AdminError::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, AdminError>;

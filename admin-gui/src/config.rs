//! The tool's own settings, kept in `%APPDATA%\banada-admin\config.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Folder holding `mock/` (the packs being edited), `site/` (what the web
    /// server serves) and `build/` (test builds that are not live).
    #[serde(default)]
    pub workspace: Option<PathBuf>,
    /// Where `site/` is served from.
    #[serde(default = "default_base_url")]
    pub base_url: String,
    /// Local port the built-in server listens on (the tunnel points at it).
    #[serde(default = "default_serve_port")]
    pub serve_port: u16,
    /// Start serving `site/` when the tool opens. Turned off by `[ stop ]`,
    /// back on by `[ start ]`.
    #[serde(default = "default_true")]
    pub auto_serve: bool,
}

fn default_base_url() -> String {
    "https://banadaapp.thomasg.ca".to_owned()
}

fn default_serve_port() -> u16 {
    banada_admin::server::DEFAULT_PORT
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Config {
            workspace: None,
            base_url: default_base_url(),
            serve_port: default_serve_port(),
            auto_serve: true,
        }
    }
}

/// The admin tool's own folder (settings, logs).
pub fn dir() -> Option<PathBuf> {
    // Debug builds only: keep test runs away from the real settings.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("BANADA_ADMIN_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    dirs::config_dir().map(|d| d.join("banada-admin"))
}

fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("config.json"))
}

pub fn load() -> Config {
    let mut config: Config = path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    // Settings saved before the hostname changed still point at the old one.
    if config.base_url.trim_end_matches('/') == "https://mods.thomasg.ca" {
        config.base_url = default_base_url();
    }
    config
}

pub fn save(config: &Config) {
    let Some(path) = path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(config) {
        let _ = std::fs::write(path, json);
    }
}

/// A sensible place to suggest on first run.
pub fn default_workspace() -> PathBuf {
    dirs::document_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("banada-workspace")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_files_still_load_with_serving_on() {
        let old = br#"{"workspace": "C:\\ws", "base_url": "https://example.com"}"#;
        let config: Config = serde_json::from_slice(old).unwrap();
        assert_eq!(config.base_url, "https://example.com");
        assert_eq!(config.serve_port, 8787);
        assert!(config.auto_serve);
    }
}

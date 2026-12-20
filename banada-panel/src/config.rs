//! The app's settings: `%APPDATA%\banada-panel\config.json`, or the `data` folder
//! next to the exe when `portable.txt` sits there (a portable copy).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    /// The Server panel's settings (folder, Java, memory, restarts).
    #[serde(flatten)]
    pub mc: mccp_panel::Settings,
}

/// Is this a portable copy (`portable.txt` next to the exe)?
pub fn is_portable() -> bool {
    exe_dir().is_some_and(|d| d.join("portable.txt").is_file())
}

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// The app's own folder (settings, logs).
pub fn dir() -> Option<PathBuf> {
    // Debug builds only: keep test runs away from the real settings.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("BANADA_PANEL_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    if is_portable() {
        return exe_dir().map(|d| d.join("data"));
    }
    dirs::config_dir().map(|d| d.join("banada-panel"))
}

fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("config.json"))
}

pub fn load() -> Config {
    path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Save, through a temp file so a crash never leaves half a file.
pub fn save(config: &Config) {
    let Some(path) = path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_vec_pretty(config) else { return };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        // On Windows, rename replaces the old file.
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_gives_the_defaults() {
        let config: Config = serde_json::from_slice(b"{}").unwrap();
        assert!(config.mc.server.is_none());
        assert_eq!(config.mc.memory_min_mb, 2048);
        assert_eq!(config.mc.memory_max_mb, 6144);
    }

    #[test]
    fn settings_round_trip() {
        let mut config = Config::default();
        config.mc.server = Some(PathBuf::from("C:\\mc"));
        config.mc.restart_at = "05:00".into();
        let json = serde_json::to_vec(&config).unwrap();
        let back: Config = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.mc.server, config.mc.server);
        assert_eq!(back.mc.restart_at, "05:00");
    }
}

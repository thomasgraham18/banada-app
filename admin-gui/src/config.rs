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
    /// When the owner last said he backed up the signing keys (seconds since
    /// 1970), from the Health page.
    #[serde(default)]
    pub keys_backed_up: Option<u64>,
    /// The release run whose result was dismissed on the Health page.
    #[serde(default)]
    pub release_seen: Option<String>,
    /// How big everything is (Ctrl + and -).
    #[serde(default)]
    pub zoom: banada_ui::Zoom,
    /// Tighter rows and gaps.
    #[serde(default)]
    pub compact: bool,
    /// The Server page's settings (folder, Java, memory, restarts), from the
    /// shared panel. Flattened, so they stay top-level `mc_…` keys in the file.
    #[serde(flatten)]
    pub mc: mccp_panel::Settings,
    /// The Minecraft pack the server's mods are compared with (pack id).
    #[serde(default)]
    pub mc_sync_pack: Option<String>,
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
            keys_backed_up: None,
            release_seen: None,
            zoom: Default::default(),
            compact: false,
            mc: mccp_panel::Settings::default(),
            mc_sync_pack: None,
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
    // A test run's own, never the real one in Documents.
    #[cfg(all(feature = "ui-testing", not(test)))]
    if let Some(dir) = dir() {
        return dir.join("workspace");
    }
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
        assert!(config.mc.server.is_none());
        assert_eq!(config.mc.memory_max_mb, 6144);
    }

    #[test]
    fn server_settings_keep_their_old_names() {
        let old = br#"{"mc_server": "C:\\mc", "mc_memory_max_mb": 8192, "mc_auto_restart": true, "mc_sync_pack": "igloo"}"#;
        let config: Config = serde_json::from_slice(old).unwrap();
        assert_eq!(config.mc.server.as_deref(), Some(std::path::Path::new("C:\\mc")));
        assert_eq!(config.mc.memory_max_mb, 8192);
        assert_eq!(config.mc.memory_min_mb, 2048);
        assert!(config.mc.auto_restart);
        assert_eq!(config.mc_sync_pack.as_deref(), Some("igloo"));
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["mc_memory_max_mb"], 8192);
        assert_eq!(json["mc_sync_pack"], "igloo");
    }
}

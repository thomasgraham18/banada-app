//! The app's settings: `%APPDATA%\banada-panel\config.json`, or the `data` folder
//! next to the exe when `portable.txt` sits there (a portable copy).

use std::path::PathBuf;

use banada_ui::Theme;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    /// The window's colours.
    #[serde(default, deserialize_with = "theme_or_default")]
    pub theme: Theme,
    /// How big everything is (Ctrl + and -).
    #[serde(default)]
    pub zoom: banada_ui::Zoom,
    /// Tighter rows and gaps.
    #[serde(default)]
    pub compact: bool,
    /// The first server's settings (folder, Java, memory, restarts). Flat, as
    /// when the panel had only the one.
    #[serde(flatten)]
    pub mc: mccp_panel::Settings,
    /// Every further server's.
    #[serde(default, rename = "more_servers", skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<mccp_panel::Settings>,
}

impl Config {
    /// The settings of server `i` in the list.
    pub fn server_mut(&mut self, i: usize) -> &mut mccp_panel::Settings {
        match i {
            0 => &mut self.mc,
            _ => &mut self.more[i - 1],
        }
    }

    pub fn servers(&self) -> impl Iterator<Item = &mccp_panel::Settings> {
        std::iter::once(&self.mc).chain(&self.more)
    }

    /// Take server `i` off the list. Its folder is not touched.
    pub fn remove(&mut self, i: usize) {
        match i {
            0 if !self.more.is_empty() => self.mc = self.more.remove(0),
            0 => self.mc = Default::default(),
            _ => {
                self.more.remove(i - 1);
            }
        }
    }
}

/// A theme this version doesn't know must not cost the other settings.
fn theme_or_default<'de, D: Deserializer<'de>>(d: D) -> Result<Theme, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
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
        assert_eq!(config.theme, Theme::Igloo);
        assert!(config.mc.server.is_none());
        assert_eq!(config.mc.memory_min_mb, 2048);
        assert_eq!(config.mc.memory_max_mb, 6144);
    }

    #[test]
    fn a_theme_it_does_not_know_is_igloo_and_costs_nothing_else() {
        for theme in [r#""plaid""#, "7", "null"] {
            let json = format!(r#"{{"theme": {theme}, "mc_server": "C:\\mc"}}"#);
            let config: Config = serde_json::from_str(&json).unwrap();
            assert_eq!(config.theme, Theme::Igloo);
            assert_eq!(config.mc.server, Some(PathBuf::from("C:\\mc")));
        }
    }

    #[test]
    fn several_servers_keep_the_first_where_older_versions_look() {
        let mut config = Config::default();
        config.mc.server = Some(PathBuf::from("C:\\a"));
        config.more.push(mccp_panel::Settings { server: Some(PathBuf::from("C:\\b")), ..Default::default() });
        let json: serde_json::Value = serde_json::to_value(&config).unwrap();
        assert_eq!(json["mc_server"], "C:\\a");
        let mut back: Config = serde_json::from_value(json).unwrap();
        assert_eq!(back.servers().count(), 2);
        back.remove(0);
        assert_eq!(back.mc.server, Some(PathBuf::from("C:\\b")));
        assert!(back.more.is_empty());
    }

    #[test]
    fn settings_round_trip() {
        let mut config = Config { theme: Theme::Dark, ..Config::default() };
        config.mc.server = Some(PathBuf::from("C:\\mc"));
        config.mc.restart_at = "05:00".into();
        let json = serde_json::to_vec(&config).unwrap();
        let back: Config = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.theme, Theme::Dark);
        assert_eq!(back.mc.server, config.mc.server);
        assert_eq!(back.mc.restart_at, "05:00");
    }
}

//! Site-wide settings that go into `catalog.json`: the owner's message to
//! everyone and his first name. Kept in `mock/site.json` (stray files at the
//! top of `mock/` are not games, so the scan ignores it) and written into the
//! catalog on every publish, so they are signed with it.

use std::{fs, path::Path};

use banada_core::buddy::Picks;
use serde::{Deserialize, Serialize};

use crate::{
    error::{AdminError, Result},
    publish::{to_json, write_atomic},
};

/// The file in `mock/` that holds them.
pub const FILE: &str = "site.json";

/// Longest message or note the admin tool writes (friends read it on Home).
pub const MAX_TEXT: usize = 500;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteSettings {
    /// Shown on every friend's Home ("Server restarts Friday 8pm").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// "Thomas": the app says "tell Thomas" and "Send to Thomas".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Buddies the owner picked by hand (see `banada_core::buddy::Picks`).
    #[serde(default, skip_serializing_if = "Picks::is_empty", deserialize_with = "banada_core::buddy::lenient_picks")]
    pub buddies: Picks,
}

impl SiteSettings {
    /// `mock/site.json`, or the defaults if there is none. A broken file is
    /// an error (rather than silently dropping the message).
    pub fn load(mock: &Path) -> Result<Self> {
        let path = mock.join(FILE);
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| AdminError::Json { what: path.display().to_string(), source }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(AdminError::io(&path, e)),
        }
    }

    pub fn save(&self, mock: &Path) -> Result<()> {
        write_atomic(&mock.join(FILE), &to_json(&self.cleaned()))
    }

    /// Trimmed, capped, and `None` when empty.
    pub fn cleaned(&self) -> Self {
        SiteSettings { message: clean_text(self.message.as_deref()), owner: clean_text(self.owner.as_deref()), buddies: self.buddies.clone() }
    }
}

/// A message or note as it goes into the catalog: trimmed, at most
/// `MAX_TEXT` characters, no control characters except line breaks, and
/// `None` when nothing is left.
pub fn clean_text(text: Option<&str>) -> Option<String> {
    let text: String = text?
        .trim()
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .take(MAX_TEXT)
        .collect();
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cleaned() {
        assert_eq!(clean_text(Some("  hi\r\nthere\t ")), Some("hi\nthere".into()));
        assert_eq!(clean_text(Some("   ")), None);
        assert_eq!(clean_text(None), None);
        assert_eq!(clean_text(Some(&"x".repeat(900))).unwrap().len(), MAX_TEXT);
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("banada-site-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(SiteSettings::load(&dir).unwrap(), SiteSettings::default());
        SiteSettings { message: Some(" Friday 8pm ".into()), owner: Some("".into()), ..Default::default() }.save(&dir).unwrap();
        assert_eq!(SiteSettings::load(&dir).unwrap(), SiteSettings { message: Some("Friday 8pm".into()), ..Default::default() });
        let _ = fs::remove_dir_all(&dir);
    }
}

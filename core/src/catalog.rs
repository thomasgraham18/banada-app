//! `catalog.json`: everything the Banada site offers, one entry per pack.
//! Each entry says which *experience* (feature) it belongs to; the client
//! hands entries to the feature that owns that experience and ignores the
//! rest (so a newer site can offer things an older app doesn't know yet).
//!
//! Replaced `games.json` (schema 1, mods only). The admin tool still writes
//! a stub `games.json` with a too-new `schema_version` so copies from before
//! the catalog say "update the app" instead of failing oddly.

use serde::{Deserialize, Serialize};

use crate::{
    buddy::Picks,
    error::{Error, Result},
    manifest::check_version,
};

/// Highest `catalog.json` `schema_version` this build understands. Purely
/// additive fields don't need a bump (unknown fields are ignored).
pub const CATALOG_SCHEMA_VERSION: u32 = 1;

/// Which part of the app an entry belongs to.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Experience {
    /// Mods for a game: installed into the game's folders, with receipts.
    #[default]
    Mods,
    /// Plain files to download wherever the player likes.
    Files,
    /// A Minecraft modpack, played through Prism Launcher (one instance per pack).
    Minecraft,
    /// Something this build doesn't know: kept as written, never shown.
    Other(String),
}

impl Experience {
    pub fn as_str(&self) -> &str {
        match self {
            Experience::Mods => "mods",
            Experience::Files => "files",
            Experience::Minecraft => "minecraft",
            Experience::Other(s) => s,
        }
    }
}

impl From<String> for Experience {
    fn from(s: String) -> Self {
        match s.as_str() {
            "mods" => Experience::Mods,
            "files" => Experience::Files,
            "minecraft" => Experience::Minecraft,
            _ => Experience::Other(s),
        }
    }
}

impl From<Experience> for String {
    fn from(e: Experience) -> Self {
        e.as_str().to_owned()
    }
}

/// One pack on the site.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// The pack id; must equal the manifest's `id`.
    pub id: String,
    pub name: String,
    /// The pack's current version (the manifest's), for display and for
    /// noticing updates without fetching every manifest.
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub experience: Experience,
    pub manifest_url: String,
    /// Mods only: which game the pack belongs to. Defaults to `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_id: Option<String>,
    /// Mods only: display name of the game. Defaults to `name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    /// "What's new" in this version, in the owner's words (from the publish).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl CatalogEntry {
    pub fn game_id(&self) -> &str {
        self.game_id.as_deref().unwrap_or(&self.id)
    }

    pub fn game_name(&self) -> &str {
        self.game_name.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub schema_version: u32,
    pub entries: Vec<CatalogEntry>,
    /// A message from the owner to everyone ("Server restarts Friday 8pm"),
    /// shown on Home. Signed with the rest, like everything here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The owner's first name ("Thomas"), so the app can say "tell Thomas"
    /// instead of "the person who runs the server".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Buddies the owner picked by hand for some friends (see `buddy`).
    #[serde(default, skip_serializing_if = "Picks::is_empty", deserialize_with = "crate::buddy::lenient_picks")]
    pub buddies: Picks,
    /// When the owner published this list (seconds since 1970); goes up with
    /// every change, so an app can tell an old list from the current one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub issued: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Catalog {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        check_version(bytes, "catalog", CATALOG_SCHEMA_VERSION)?;
        serde_json::from_slice(bytes).map_err(|source| Error::Parse {
            what: "catalog",
            source,
        })
    }

    /// The owner's message, trimmed, if there is one.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref().map(str::trim).filter(|m| !m.is_empty())
    }

    /// The entries for one experience, in catalog order.
    pub fn of<'a>(
        &'a self,
        experience: &'a Experience,
    ) -> impl Iterator<Item = &'a CatalogEntry> + 'a {
        self.entries.iter().filter(move |e| &e.experience == experience)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = include_str!("../../example-server/catalog.json");

    #[test]
    fn notes_message_and_owner_are_optional() {
        let c = Catalog::parse(br#"{"schema_version":1,"entries":[{"id":"a","name":"A","manifest_url":"x","notes":"Added Create"}],"message":"  Restart Friday  ","owner":"Thomas"}"#).unwrap();
        assert_eq!(c.entries[0].notes.as_deref(), Some("Added Create"));
        assert_eq!((c.message(), c.owner.as_deref()), (Some("Restart Friday"), Some("Thomas")));
        let plain = Catalog::parse(br#"{"schema_version":1,"entries":[]}"#).unwrap();
        assert_eq!((plain.message(), plain.owner.as_deref()), (None, None));
        // Left out when empty, so catalogs without them stay byte-identical.
        assert!(!serde_json::to_string(&plain).unwrap().contains("message"));
    }

    #[test]
    fn parses_the_example_catalog() {
        let c = Catalog::parse(CATALOG.as_bytes()).unwrap();
        let mods: Vec<_> = c.of(&Experience::Mods).collect();
        assert_eq!(mods.len(), 2);
        // Both example mod packs belong to the same game.
        assert_eq!(mods[0].game_id(), mods[1].game_id());
        assert!(c.of(&Experience::Files).count() >= 1);
    }

    #[test]
    fn defaults_and_unknown_experiences() {
        let e: CatalogEntry = serde_json::from_str(r#"{"id":"a","name":"A","manifest_url":"u"}"#).unwrap();
        assert_eq!((e.game_id(), e.game_name()), ("a", "A"));
        assert_eq!(e.experience, Experience::Mods);
        let e: CatalogEntry =
            serde_json::from_str(r#"{"id":"a","name":"A","manifest_url":"u","experience":"holograms"}"#).unwrap();
        assert_eq!(e.experience, Experience::Other("holograms".into()));
        // Written back unchanged.
        assert!(serde_json::to_string(&e).unwrap().contains(r#""experience":"holograms""#));
    }

    #[test]
    fn newer_catalog_asks_for_an_update() {
        let err = Catalog::parse(br#"{"schema_version": 2, "entries": [], "x": {}}"#).unwrap_err();
        assert!(matches!(err, Error::UnsupportedVersion { .. }), "{err:?}");
    }
}

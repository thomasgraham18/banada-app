//! Types for `manifests/<id>.json`, plus parsing. (The list of packs is
//! `catalog.json`: see `crate::catalog`.)
//!
//! Design notes:
//! * `Sha256` and `RelPath` are "newtypes": they wrap a String/bytes but can
//!   only be created through validation, so the rest of the code can trust them.
//!   Serde runs the validation while parsing (`try_from`).
//! * We deliberately do NOT use `deny_unknown_fields`: a newer server may add
//!   optional fields and older clients should keep working. Changes that old
//!   clients can't safely ignore bump `schema_version` instead.

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Highest manifest `schema_version` this build understands.
pub const SUPPORTED_SCHEMA_VERSION: u32 = 3;

// ---------------------------------------------------------------- Sha256 ---

/// A SHA-256 digest. Serialized as 64 lowercase hex characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256([u8; 32]);

impl Sha256 {
    /// Hash some bytes (handy for tests; file hashing streams in later steps).
    pub fn of_bytes(data: &[u8]) -> Self {
        use sha2::Digest;
        Sha256(sha2::Sha256::digest(data).into())
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Sha256(bytes)
    }

    pub fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// First two hex characters; the blob folder name on the server.
    pub fn prefix(&self) -> String {
        format!("{:02x}", self.0[0])
    }

    pub fn from_hex(s: &str) -> std::result::Result<Self, String> {
        // Only lowercase is allowed so every hash has exactly one spelling.
        if s.len() != 64 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("`{s}` is not a 64-character lowercase hex SHA-256"));
        }
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            // Safe: we checked every character is ASCII hex above.
            *byte = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap();
        }
        Ok(Sha256(out))
    }
}

impl fmt::Debug for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256({})", self.to_hex())
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl TryFrom<String> for Sha256 {
    type Error = String;
    fn try_from(s: String) -> std::result::Result<Self, String> {
        Sha256::from_hex(&s)
    }
}

impl From<Sha256> for String {
    fn from(h: Sha256) -> String {
        h.to_hex()
    }
}

// serde(try_from/into) reuses the conversions above.
impl Serialize for Sha256 {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Sha256 {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Sha256::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

// --------------------------------------------------------------- RelPath ---

/// A relative path with forward slashes that is safe to join onto a root.
///
/// This is the *lexical* check (rules about the text). Resolving it to a real
/// location and checking for symlinks/junctions comes with `paths.rs`.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize)]
#[serde(transparent)]
pub struct RelPath(String);

const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "COM0", "COM¹", "COM²", "COM³", "CONIN$", "CONOUT$", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5",
    "LPT6", "LPT7", "LPT8", "LPT9", "LPT0", "LPT¹", "LPT²", "LPT³",
];

impl RelPath {
    pub fn new(s: impl Into<String>) -> std::result::Result<Self, String> {
        let s = s.into();
        Self::validate(&s)?;
        Ok(RelPath(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Components separated by `/`.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    fn validate(s: &str) -> std::result::Result<(), String> {
        let bad = |why: &str| Err(format!("unsafe path `{s}`: {why}"));
        if s.is_empty() {
            return bad("it is empty");
        }
        if s.starts_with('/') {
            return bad("it is absolute");
        }
        if s.contains('\\') {
            return bad("use forward slashes only");
        }
        if s.chars().any(|c| c.is_control() || "<>\"|?*".contains(c)) {
            return bad("it contains characters Windows doesn't allow");
        }
        for part in s.split('/') {
            if part.is_empty() {
                return bad("it has an empty component");
            }
            if part == "." || part == ".." {
                return bad("`.` and `..` are not allowed");
            }
            // ':' catches drive letters (C:) and NTFS alternate data streams (file:stream).
            if part.contains(':') {
                return bad("`:` is not allowed");
            }
            if part.ends_with('.') || part.ends_with(' ') {
                return bad("components can't end with a dot or space");
            }
            // Windows treats "con.txt" (and "con .txt") like "con", so
            // compare only the stem, without trailing spaces.
            let stem = part.split('.').next().unwrap_or(part).trim_end().to_ascii_uppercase();
            if RESERVED_NAMES.contains(&stem.as_str()) {
                return bad("it uses a reserved Windows name");
            }
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for RelPath {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        RelPath::new(s).map_err(serde::de::Error::custom)
    }
}

// ------------------------------------------------------------- Locations ---

/// What kind of place a location is, i.e. how the installer finds it.
///
/// Serialized in snake_case (`"downloads"`, `"app_data"`, ...). A kind this
/// build doesn't know parses as `Unknown`, and `Manifest::parse` then says
/// "update the app" instead of "the server is broken".
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    /// A game's install folder: found through Steam (`steam_app_id`, or
    /// `folder` inside `steamapps\common`), else the player picks it.
    Game,
    /// `<steam library>\steamapps\workshop\content\<steam_app_id>[\<folder>]`.
    SteamWorkshop,
    /// The player picks the folder when installing (remembered afterwards).
    Ask,
    /// A path written in the manifest: `C:/Games/Foo` or `%USERPROFILE%/Foo`.
    Custom,
    Documents,
    Downloads,
    Desktop,
    Pictures,
    Music,
    Videos,
    /// The user's profile folder (`C:\Users\<name>`).
    Home,
    /// `%APPDATA%` (Roaming).
    AppData,
    /// `%LOCALAPPDATA%`.
    LocalAppData,
    /// `%PROGRAMDATA%` (shared by every user of the PC).
    ProgramData,
    /// `<home>\Saved Games`.
    SavedGames,
    /// A Prism Launcher instance that Banada owns: `folder` (always
    /// `Banada-<pack id>`) inside Prism's instances folder, which the client
    /// finds and hands in. Only Minecraft packs use it; it is not in `ALL`,
    /// so the mods editor never offers it.
    PrismInstance,
    /// Any kind a newer server knows and this build doesn't.
    #[serde(other)]
    Unknown,
}

impl LocationKind {
    /// Every kind this build understands, in the order an editor lists them.
    pub const ALL: [LocationKind; 15] = [
        LocationKind::Game,
        LocationKind::SteamWorkshop,
        LocationKind::Ask,
        LocationKind::Custom,
        LocationKind::Documents,
        LocationKind::Downloads,
        LocationKind::Desktop,
        LocationKind::Pictures,
        LocationKind::Music,
        LocationKind::Videos,
        LocationKind::Home,
        LocationKind::AppData,
        LocationKind::LocalAppData,
        LocationKind::ProgramData,
        LocationKind::SavedGames,
    ];

    /// A standard Windows folder (`KnownFolders` finds it, `folder` is a subfolder in it)?
    pub fn is_known_folder(self) -> bool {
        !matches!(
            self,
            LocationKind::Game
                | LocationKind::SteamWorkshop
                | LocationKind::Ask
                | LocationKind::Custom
                | LocationKind::PrismInstance
                | LocationKind::Unknown
        )
    }

    /// Does the player (or game detection) supply this folder at install time?
    pub fn is_chosen(self) -> bool {
        matches!(self, LocationKind::Game | LocationKind::Ask)
    }

    /// Plain-English name, for messages and the editor ("Downloads", "AppData", ...).
    pub fn label(self) -> &'static str {
        match self {
            LocationKind::Game => "game",
            LocationKind::SteamWorkshop => "Steam Workshop",
            LocationKind::Ask => "chosen",
            LocationKind::Custom => "custom",
            LocationKind::Documents => "Documents",
            LocationKind::Downloads => "Downloads",
            LocationKind::Desktop => "Desktop",
            LocationKind::Pictures => "Pictures",
            LocationKind::Music => "Music",
            LocationKind::Videos => "Videos",
            LocationKind::Home => "user",
            LocationKind::AppData => "AppData",
            LocationKind::LocalAppData => "Local AppData",
            LocationKind::ProgramData => "ProgramData",
            LocationKind::SavedGames => "Saved Games",
            LocationKind::PrismInstance => "Minecraft instance",
            LocationKind::Unknown => "unknown",
        }
    }
}

/// One place a pack puts files, and how to find it on the player's PC.
/// Every field but `kind` is optional; which ones matter depends on the kind.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Location {
    pub kind: LocationKind,
    /// `game`: lets Steam find the game. `steam_workshop`: required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<u32>,
    /// `game`: the game's folder name inside `steamapps\common` (a fallback
    /// for detection). `steam_workshop`: the item folder below the app's
    /// content folder. Standard folders: a subfolder of it (`My Games/Foo`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// `custom` only: `C:/Games/Foo` or `%ENV_VAR%/Foo` (the variable must
    /// be the first part). Checked by `parse_custom_path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// A file that should exist in the folder. `game`/`ask`: the player is
    /// warned if their folder lacks it (and may go ahead anyway). Every other
    /// kind: the install stops if it is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_file: Option<RelPath>,
    /// Shown when the player is asked to pick the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Location {
    /// A location of this kind with nothing else set.
    pub fn new(kind: LocationKind) -> Self {
        Location {
            kind,
            steam_app_id: None,
            folder: None,
            path: None,
            verify_file: None,
            hint: None,
        }
    }

    /// `folder` as a checked relative path (`None` when unset or blank).
    pub fn folder_path(&self) -> std::result::Result<Option<RelPath>, String> {
        self.folder
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(RelPath::new)
            .transpose()
    }

    /// What to tell the player when asking for this folder. `key` is the
    /// location's name in the pack.
    pub fn picker_hint(&self, key: &str) -> String {
        if let Some(h) = self.hint.as_deref().map(str::trim).filter(|h| !h.is_empty()) {
            return h.to_owned();
        }
        match (&self.verify_file, self.kind) {
            // Backslashes: that's how Windows shows paths to the player.
            (Some(v), _) => format!("Pick the folder that contains {}.", v.as_str().replace('/', "\\")),
            (None, LocationKind::Game) => "Pick the game's folder.".into(),
            (None, _) => format!("Pick the folder for \"{key}\"."),
        }
    }

    /// Rules serde can't express. `key` is only used in messages.
    fn validate(&self, key: &str) -> std::result::Result<(), String> {
        self.folder_path().map_err(|e| format!("location `{key}`: folder: {e}"))?;
        match self.kind {
            LocationKind::SteamWorkshop if self.steam_app_id.is_none() => {
                Err(format!("location `{key}`: a Steam Workshop location needs the game's steam_app_id"))
            }
            LocationKind::Custom => {
                let path = self.path.as_deref().unwrap_or("");
                parse_custom_path(path).map(|_| ()).map_err(|e| format!("location `{key}`: {e}"))
            }
            // One folder directly in the instances folder (its name is the
            // instance's id in Prism).
            LocationKind::PrismInstance => match self.folder_path() {
                Ok(Some(f)) if !f.as_str().contains('/') => Ok(()),
                _ => Err(format!("location `{key}`: a Minecraft instance needs its folder name")),
            },
            _ => Ok(()),
        }
    }
}

/// Where a `custom` path starts: a drive (`C:`) or an environment variable.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CustomStart {
    Drive(char),
    Var(String),
}

/// Split a `custom` location's path into where it starts and the (checked)
/// rest. Back- and forward slashes both work. Only the first part may be a
/// variable (`%USERPROFILE%`) or drive (`C:`); every other part follows the
/// same rules as a file path, so `..` can't climb out.
pub fn parse_custom_path(text: &str) -> std::result::Result<(CustomStart, Option<RelPath>), String> {
    let text = text.trim().replace('\\', "/");
    let text = text.trim_end_matches('/');
    let (first, rest) = text.split_once('/').unwrap_or((text, ""));
    let start = if first.len() == 2 && first.ends_with(':') && first.as_bytes()[0].is_ascii_alphabetic() {
        CustomStart::Drive(first.as_bytes()[0].to_ascii_uppercase() as char)
    } else if first.len() > 2
        && first.starts_with('%')
        && first.ends_with('%')
        && first[1..first.len() - 1]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'(' || b == b')')
    {
        CustomStart::Var(first[1..first.len() - 1].to_owned())
    } else if text.is_empty() {
        return Err("a custom location needs a path".into());
    } else {
        return Err(format!(
            "custom path `{text}` must start with a drive (C:/...) or an environment variable (%USERPROFILE%/...)"
        ));
    };
    let rest = if rest.is_empty() { None } else { Some(RelPath::new(rest)?) };
    Ok((start, rest))
}

/// Is `key` usable as a location name? It names a folder in the admin's
/// mock pack, so: one valid path component, at most 64 characters.
pub fn is_location_key(key: &str) -> bool {
    key.len() <= 64 && !key.contains('/') && RelPath::new(key).is_ok()
}

/// What to do with a file. Only `Replace` exists today; the enum is here so
/// later versions can add e.g. merging into plugins.txt. An unknown action
/// fails to parse, so an old client never silently overwrites a shared file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    #[default]
    Replace,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct FileEntry {
    /// The key of the pack location this file goes in. (Schema 1-2 called
    /// this `root` and used fixed tokens like `GAME`; those still parse.)
    #[serde(alias = "root")]
    pub location: String,
    pub path: RelPath,
    pub sha256: Sha256,
    pub size: u64,
    #[serde(default)]
    pub action: FileAction,
}

/// A parsed manifest. Older formats (schema 1 `detection`, schema 2
/// `targets`) are converted to `locations` while parsing, so the rest of
/// the code only ever sees this shape.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "RawManifest")]
pub struct Manifest {
    pub schema_version: u32,
    /// Identifies this mod pack (receipts are keyed by it).
    pub id: String,
    /// The game this pack is for (several packs can share one).
    pub game_id: String,
    pub name: String,
    pub version: String,
    /// One or two sentences shown in the client.
    #[serde(default)]
    pub description: String,
    /// Ids of other packs this one needs installed too. Display only for now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Where the files go, by key (the folder names in the admin's mock pack).
    pub locations: BTreeMap<String, Location>,
    pub files: Vec<FileEntry>,
    /// Minecraft packs only: the game version, mod loader and server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft: Option<crate::minecraft::MinecraftInfo>,
    /// Download packs only: a look at a file before it is fetched, by path.
    /// Made at publish; older apps ignore it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub previews: BTreeMap<String, Preview>,
    /// Download packs only: when each top file or folder was put up (seconds
    /// since 1970), by its name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub added: BTreeMap<String, u64>,
}

/// What can be seen of a file without fetching it. Its words and picture come
/// from someone's file: whoever shows them treats them as untrusted.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Preview {
    /// The first lines of a text file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A small JPEG of a picture, in base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// Something only for looks that can't be read is left out, never refused.
fn lenient<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> std::result::Result<T, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Manifest {
    /// The location with this key.
    pub fn location(&self, key: &str) -> Option<&Location> {
        self.locations.get(key)
    }

    /// Does any file go into this location?
    pub fn uses(&self, key: &str) -> bool {
        self.files.iter().any(|f| f.location == key)
    }

    /// The locations that hold at least one file, in key order.
    pub fn used_locations(&self) -> impl Iterator<Item = (&String, &Location)> {
        self.locations.iter().filter(|(k, _)| self.uses(k))
    }

    /// Total download size of every file in the pack, in bytes.
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// Ids may only contain letters, digits, `-` and `_` (1 to 64 characters).
pub fn is_safe_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// ---------------------------------------------------------------- Legacy ---
//
// Schema 1 and 2 described places with fixed root tokens. These types are
// only used to read old manifests, receipts and admin settings.

/// A schema 1-2 root token (`GAME`, `DOCUMENTS`, ...).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Root {
    Game,
    Documents,
    AppData,
    LocalAppData,
    SteamWorkshop,
}

impl Root {
    /// The token as written in old JSON (`"APP_DATA"`, ...).
    pub fn token(self) -> &'static str {
        match self {
            Root::Game => "GAME",
            Root::Documents => "DOCUMENTS",
            Root::AppData => "APP_DATA",
            Root::LocalAppData => "LOCAL_APP_DATA",
            Root::SteamWorkshop => "STEAM_WORKSHOP",
        }
    }

    /// Read a token from old JSON.
    pub fn from_token(token: &str) -> Option<Root> {
        [Root::Game, Root::Documents, Root::AppData, Root::LocalAppData, Root::SteamWorkshop]
            .into_iter()
            .find(|r| r.token() == token)
    }

    /// The location kind that replaced this root.
    pub fn kind(self) -> LocationKind {
        match self {
            Root::Game => LocationKind::Game,
            Root::Documents => LocationKind::Documents,
            Root::AppData => LocationKind::AppData,
            Root::LocalAppData => LocationKind::LocalAppData,
            Root::SteamWorkshop => LocationKind::SteamWorkshop,
        }
    }
}

/// Schema 2: how a target was found.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolver {
    Steam,
    Gog,
    Epic,
    Documents,
    AppData,
    LocalAppData,
    SteamWorkshop,
}

impl Resolver {
    /// The root token that files used to say "put me in this target".
    pub fn root(self) -> Root {
        match self {
            Resolver::Steam | Resolver::Gog | Resolver::Epic => Root::Game,
            Resolver::Documents => Root::Documents,
            Resolver::AppData => Root::AppData,
            Resolver::LocalAppData => Root::LocalAppData,
            Resolver::SteamWorkshop => Root::SteamWorkshop,
        }
    }

    pub fn is_game_install(self) -> bool {
        self.root() == Root::Game
    }
}

/// Schema 2: one place a pack's files went (one per root).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Target {
    pub resolver: Resolver,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_file: Option<RelPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picker_hint: Option<String>,
}

impl Target {
    /// The location this target became.
    pub fn to_location(&self) -> Location {
        let id = self.app_id.as_deref().map(str::trim).and_then(|s| s.parse().ok());
        Location {
            kind: self.resolver.root().kind(),
            // Only Steam ids mean anything now (GOG/Epic were never detected).
            steam_app_id: match self.resolver {
                Resolver::Steam | Resolver::SteamWorkshop => id,
                _ => None,
            },
            folder: self.folder.clone(),
            path: None,
            verify_file: self.verify_file.clone(),
            hint: self.picker_hint.clone(),
        }
    }
}

/// Schema 1: how to find the game folder.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Detection {
    #[serde(default)]
    pub steam_appid: Option<u32>,
    #[serde(default)]
    pub gog_id: Option<String>,
    #[serde(default)]
    pub epic_app_name: Option<String>,
    pub validation_exe: RelPath,
    pub picker_hint: String,
}

impl Detection {
    /// The game location this became.
    pub fn to_location(&self) -> Location {
        Location {
            steam_app_id: self.steam_appid,
            verify_file: Some(self.validation_exe.clone()),
            hint: Some(self.picker_hint.clone()),
            ..Location::new(LocationKind::Game)
        }
    }
}

/// The manifest as it appears on the wire, in any schema version.
#[derive(Deserialize)]
struct RawManifest {
    schema_version: u32,
    id: String,
    game_id: String,
    name: String,
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    requires: Vec<String>,
    #[serde(default)]
    locations: BTreeMap<String, Location>,
    #[serde(default)]
    detection: Option<Detection>,
    #[serde(default)]
    targets: Vec<Target>,
    files: Vec<FileEntry>,
    #[serde(default)]
    minecraft: Option<crate::minecraft::MinecraftInfo>,
    #[serde(default, deserialize_with = "lenient")]
    previews: BTreeMap<String, Preview>,
    #[serde(default, deserialize_with = "lenient")]
    added: BTreeMap<String, u64>,
}

impl TryFrom<RawManifest> for Manifest {
    type Error = String;

    fn try_from(raw: RawManifest) -> std::result::Result<Self, String> {
        let mut locations = raw.locations;
        // Schema 1-2: each root token the files use becomes a location of
        // the same name, set up from its target (or the old `detection`).
        if locations.is_empty() {
            for file in &raw.files {
                let Some(root) = Root::from_token(&file.location) else {
                    continue; // `validate` reports the unknown location
                };
                let target = raw.targets.iter().find(|t| t.resolver.root() == root);
                let location = match (target, root) {
                    (Some(t), _) => t.to_location(),
                    (None, Root::Game) => raw
                        .detection
                        .as_ref()
                        .map(Detection::to_location)
                        .unwrap_or_else(|| Location::new(LocationKind::Game)),
                    (None, _) => Location::new(root.kind()),
                };
                locations.entry(file.location.clone()).or_insert(location);
            }
        }
        Ok(Manifest {
            schema_version: raw.schema_version,
            id: raw.id,
            game_id: raw.game_id,
            name: raw.name,
            version: raw.version,
            description: raw.description,
            requires: raw.requires,
            locations,
            files: raw.files,
            minecraft: raw.minecraft,
            previews: raw.previews,
            added: raw.added,
        })
    }
}

// --------------------------------------------------------------- Parsing ---

/// Read just `schema_version` first so a too-new file gives the friendly
/// "update the app" error even if the rest of its shape has changed.
pub(crate) fn check_version(bytes: &[u8], what: &'static str, supported: u32) -> Result<()> {
    #[derive(Deserialize)]
    struct VersionOnly {
        schema_version: u32,
    }
    let v: VersionOnly =
        serde_json::from_slice(bytes).map_err(|source| Error::Parse { what, source })?;
    if v.schema_version > supported {
        return Err(Error::UnsupportedVersion {
            what,
            found: v.schema_version,
            supported,
        });
    }
    Ok(())
}

impl Manifest {
    /// Parse and validate a manifest from the exact bytes the server sent.
    /// (Callers keep the raw bytes too; a signature check will need them.)
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        check_version(bytes, "manifest", SUPPORTED_SCHEMA_VERSION)?;
        let m: Manifest = serde_json::from_slice(bytes).map_err(|source| Error::Parse {
            what: "manifest",
            source,
        })?;
        m.validate()?;
        Ok(m)
    }

    /// Rules that serde can't express. Publishing runs this too, so whatever
    /// the admin tool writes, a client accepts.
    pub fn validate(&self) -> Result<()> {
        // Ids become file names (receipts, backups), so keep them boring.
        for id in [&self.id, &self.game_id] {
            if !is_safe_id(id) {
                return Err(Error::InvalidManifest(format!("bad id `{id}`")));
            }
        }
        let mut keys = HashSet::new();
        for (key, location) in &self.locations {
            if !is_location_key(key) {
                return Err(Error::InvalidManifest(format!("bad location name `{key}`")));
            }
            if !keys.insert(key.to_lowercase()) {
                return Err(Error::InvalidManifest(format!(
                    "two locations are both called `{key}` (names ignore case)"
                )));
            }
            if location.kind == LocationKind::Unknown {
                // Written by a newer admin tool: this build can't install it.
                return Err(Error::UnsupportedVersion {
                    what: "manifest",
                    found: self.schema_version,
                    supported: SUPPORTED_SCHEMA_VERSION,
                });
            }
            location.validate(key).map_err(Error::InvalidManifest)?;
        }
        // Windows paths are case-insensitive, so "Mods/A.txt" and "mods/a.txt"
        // would be the same file; reject the ambiguity.
        let mut seen = HashSet::new();
        for f in &self.files {
            if !self.locations.contains_key(&f.location) {
                return Err(Error::InvalidManifest(format!(
                    "{} goes to location `{}`, which the pack doesn't define",
                    f.path.as_str(),
                    f.location
                )));
            }
            if !seen.insert((f.location.to_lowercase(), f.path.as_str().to_lowercase())) {
                return Err(Error::InvalidManifest(format!(
                    "file listed twice: {}",
                    f.path.as_str()
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../example-server/manifests/example-game.json");

    #[test]
    fn parses_example_files() {
        let m = Manifest::parse(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(m.files.len(), 2);
        assert_eq!(m.location("GAME").unwrap().kind, LocationKind::Game);
        assert_eq!(m.files[0].action, FileAction::Replace);
        assert_eq!(m.total_size(), 24 + 22);
    }

    #[test]
    fn example_blob_hashes_match_files_on_disk() {
        let m = Manifest::parse(EXAMPLE.as_bytes()).unwrap();
        for f in &m.files {
            let p = format!(
                "{}/../example-server/blobs/{}/{}",
                env!("CARGO_MANIFEST_DIR"),
                f.sha256.prefix(),
                f.sha256
            );
            let data = std::fs::read(&p).unwrap();
            assert_eq!(Sha256::of_bytes(&data), f.sha256);
            assert_eq!(data.len() as u64, f.size);
        }
    }

    #[test]
    fn rejects_unsafe_paths() {
        for p in [
            "", "/abs", "C:/x", "..", "a/../b", "a\\b", "a//b", "con", "NUL.txt", "nul .txt", "COM0", "lpt³.log", "a/b.", "a/b ",
            "f.txt:stream", "a/b?c", "./a",
        ] {
            assert!(RelPath::new(p).is_err(), "should reject {p:?}");
        }
        for p in ["a.txt", "My Games/x/settings.ini", "mods/.hidden"] {
            assert!(RelPath::new(p).is_ok(), "should accept {p:?}");
        }
    }

    #[test]
    fn sha256_must_be_lowercase_64_hex() {
        assert!(Sha256::from_hex(&"a".repeat(64)).is_ok());
        assert!(Sha256::from_hex(&"A".repeat(64)).is_err());
        assert!(Sha256::from_hex("abcd").is_err());
    }

    #[test]
    fn newer_schema_gives_update_message() {
        let json = r#"{"schema_version": 99, "something": "new"}"#;
        let err = Manifest::parse(json.as_bytes()).unwrap_err();
        assert!(matches!(err, Error::UnsupportedVersion { found: 99, .. }));
    }

    #[test]
    fn rejects_case_insensitive_duplicates() {
        let mut m: Manifest = serde_json::from_str(EXAMPLE).unwrap();
        let mut dup = m.files.iter().find(|f| f.location == "GAME").unwrap().clone();
        dup.path = RelPath::new("MODS/README.TXT").unwrap();
        m.files.push(dup);
        let bytes = serde_json::to_vec(&m).unwrap();
        assert!(matches!(
            Manifest::parse(&bytes),
            Err(Error::InvalidManifest(_))
        ));
    }

    #[test]
    fn requires_is_optional_and_round_trips() {
        let mut m = Manifest::parse(EXAMPLE.as_bytes()).unwrap();
        assert!(m.requires.is_empty());
        // Empty lists are left out.
        assert!(!serde_json::to_string(&m).unwrap().contains("requires"));

        m.requires = vec!["base-pack".into(), "other".into()];
        let bytes = serde_json::to_vec(&m).unwrap();
        assert_eq!(Manifest::parse(&bytes).unwrap(), m);
    }

    /// Schema 3: free location names and kinds.
    const FREE: &str = r#"{
      "schema_version": 3, "id": "p", "game_id": "g", "name": "P", "version": "1.0.0",
      "locations": {
        "DOWNLOADS": { "kind": "downloads" },
        "Tool":      { "kind": "ask", "hint": "Pick the tool folder" },
        "Cfg":       { "kind": "custom", "path": "%USERPROFILE%/Saved Games/Foo" },
        "GAME":      { "kind": "game" },
        "Unused":    { "kind": "app_data", "folder": "X" }
      },
      "files": [
        { "location": "DOWNLOADS", "path": "a.zip", "size": 24,
          "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
        { "location": "Tool", "path": "b.txt", "size": 24,
          "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
        { "location": "Cfg", "path": "c.txt", "size": 24,
          "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
        { "location": "GAME", "path": "d.txt", "size": 24,
          "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" }
      ]
    }"#;

    #[test]
    fn free_locations_parse_and_round_trip() {
        let m = Manifest::parse(FREE.as_bytes()).unwrap();
        assert_eq!(m.location("DOWNLOADS").unwrap().kind, LocationKind::Downloads);
        // A game location with nothing set is fine: the player picks the folder.
        assert_eq!(m.location("GAME").unwrap(), &Location::new(LocationKind::Game));
        let used: Vec<&str> = m.used_locations().map(|(k, _)| k.as_str()).collect();
        assert_eq!(used, ["Cfg", "DOWNLOADS", "GAME", "Tool"]);
        let json = serde_json::to_vec(&m).unwrap();
        assert_eq!(Manifest::parse(&json).unwrap(), m);
        assert!(!String::from_utf8(json).unwrap().contains("\"root\""));
    }

    #[test]
    fn location_rules() {
        let bad = |from: &str, to: &str, why: &str| {
            let text = FREE.replacen(from, to, 1);
            let err = Manifest::parse(text.as_bytes()).unwrap_err();
            assert!(err.to_string().contains(why), "{to}: {err}");
        };
        bad(r#""location": "Tool""#, r#""location": "Nope""#, "doesn't define");
        bad(r#""folder": "X""#, r#""folder": "../X""#, "folder");
        bad(r#""Unused":"#, r#""cfg": { "kind": "home" }, "Unused":"#, "ignore case");
        bad(r#""%USERPROFILE%/Saved Games/Foo""#, r#""%USERPROFILE%/../Foo""#, "..");
        bad(r#""%USERPROFILE%/Saved Games/Foo""#, r#""Saved Games/Foo""#, "must start with");
        bad(r#""%USERPROFILE%/Saved Games/Foo""#, r#""""#, "needs a path");
        bad(r#""kind": "downloads""#, r#""kind": "steam_workshop""#, "steam_app_id");
        // A kind from the future: "update the app", not "the server is broken".
        let future = FREE.replacen(r#""kind": "downloads""#, r#""kind": "onedrive""#, 1);
        assert!(matches!(Manifest::parse(future.as_bytes()), Err(Error::UnsupportedVersion { .. })));
    }

    #[test]
    fn custom_paths() {
        let (start, rest) = parse_custom_path(r"c:\Games\Foo\").unwrap();
        assert_eq!((start, rest.unwrap().as_str()), (CustomStart::Drive('C'), "Games/Foo"));
        let (start, rest) = parse_custom_path("%ProgramFiles(x86)%").unwrap();
        assert_eq!((start, rest), (CustomStart::Var("ProgramFiles(x86)".into()), None));
        for bad in ["", "Foo", "/abs", "%%/x", "%A B%/x", "C:/a/../b", "CC:/x", "%A%/b:c"] {
            assert!(parse_custom_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn schema_2_targets_become_locations() {
        const V2: &str = r#"{
          "schema_version": 2, "id": "ws", "game_id": "ws", "name": "WS", "version": "1.0.0",
          "targets": [ { "resolver": "steam_workshop", "app_id": "480", "folder": "123456" },
                       { "resolver": "app_data", "folder": "Foo", "verify_file": "foo.cfg" } ],
          "files": [ { "root": "STEAM_WORKSHOP", "path": "mod.txt", "size": 24,
                       "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
                     { "root": "APP_DATA", "path": "a.txt", "size": 24,
                       "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" } ]
        }"#;
        let m = Manifest::parse(V2.as_bytes()).unwrap();
        let ws = m.location("STEAM_WORKSHOP").unwrap();
        assert_eq!((ws.kind, ws.steam_app_id, ws.folder.as_deref()), (LocationKind::SteamWorkshop, Some(480), Some("123456")));
        let ad = m.location("APP_DATA").unwrap();
        assert_eq!((ad.kind, ad.folder.as_deref()), (LocationKind::AppData, Some("Foo")));
        assert_eq!(ad.verify_file.as_ref().unwrap().as_str(), "foo.cfg");
    }

    #[test]
    fn schema_1_detection_becomes_the_game_location() {
        const V1: &str = r#"{
          "schema_version": 1, "id": "g", "game_id": "g", "name": "G", "version": "1.0.0",
          "detection": { "steam_appid": 480, "validation_exe": "Game.exe", "picker_hint": "Pick it." },
          "files": [ { "root": "GAME", "path": "a.txt", "size": 1,
                       "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" },
                     { "root": "DOCUMENTS", "path": "b.txt", "size": 1,
                       "sha256": "3aed4ee1bd254f48c4cbce5bb11a90f7007dc84dbfd65d575a867b0de221a9a4" } ]
        }"#;
        let m = Manifest::parse(V1.as_bytes()).unwrap();
        let game = m.location("GAME").unwrap();
        assert_eq!((game.steam_app_id, game.hint.as_deref()), (Some(480), Some("Pick it.")));
        assert_eq!(m.location("DOCUMENTS").unwrap(), &Location::new(LocationKind::Documents));
        assert_eq!(m.locations.len(), 2);
    }

    #[test]
    fn unknown_action_is_rejected() {
        let bad = EXAMPLE.replacen(
            "\"size\": 24",
            "\"size\": 24, \"action\": \"merge\"",
            1,
        );
        assert!(Manifest::parse(bad.as_bytes()).is_err());
    }

    #[test]
    fn root_tokens_match_serde() {
        for r in [Root::Game, Root::Documents, Root::AppData, Root::LocalAppData, Root::SteamWorkshop] {
            assert_eq!(serde_json::to_value(r).unwrap(), serde_json::Value::String(r.token().into()));
        }
    }
}

//! Admin tooling: turn a "mock directory" into the static site that clients
//! download from (`catalog.json`, `manifests/<id>.json`, `blobs/<xx>/<sha256>`).
//!
//! The mock directory is plain folders on disk, laid out as each pack's files
//! should appear in the places they install to:
//!
//! ```text
//! mock/
//!   skyrim-se/                      one folder per game (the game id)
//!     game.json                     optional: { "name" } (older files may also have
//!                                     "detection", "store", "install_folder")
//!     survival-playthrough/         one folder per pack (the pack id, unique across all games)
//!       pack.json                   optional: "name", "description", "version" (a pin),
//!                                     "requires" ("other-pack, another"), "draft": true,
//!                                     "sources" { "GAME/Data/Foo.esp": "C:\where\it\came\from" },
//!                                     "locations" { "GAME": { "kind": "game", "steam_app_id": "489830" },
//!                                                   "Tool": { "kind": "ask", "hint": "Pick MO2's folder" } }
//!       GAME/Data/Foo.esp           every top-level folder is a *location*; its name is its key
//!       Downloads/readme.pdf
//!       Tool/...
//! ```
//!
//! A location's kind (and settings) come from pack.json `locations`. A folder
//! without an entry gets a kind from its name (`DOWNLOADS` -> downloads,
//! `GAME` -> game, `APPDATA` -> appdata, ...; see `scan::default_kind`), and
//! any other name is `ask`: the player picks the folder when installing.
//! Older pack.json `targets` are read as locations. A `GAME` folder without
//! settings uses the game's legacy `detection`, if it has one.
//!
//! Problems are errors (a client couldn't use the pack, or it isn't safe:
//! publishing refuses it) or warnings (shown, but publishing goes ahead).
//! Drafts are never published (unless named in `PublishOptions::only`).
//! `requires` and `locations` are copied into the manifest; `sources` stays
//! on the admin side.
//!
//! Modules:
//! * [`scan`]: read and hash a mock directory (with an optional [`HashCache`]).
//! * [`publish`]: write the site ([`publish`], [`publish_with`]), preview it
//!   ([`plan`]), and [`check`] / [`prune`] it.
//! * [`workspace`]: edit the mock directory from a GUI (games, packs, and one
//!   pack's file tree), with every path validated and links refused.
//!
//! * [`minecraft`]: import the owner's Prism instance export as a Minecraft pack.
//! * [`pack_details`]: a pack's version and author, the same in Banada and Prism.
//! * [`prism_sync`]: keep a pack and the server's mods in step with the owner's Prism instance.
//! * [`mcsync`]: does the pack's Minecraft and loader suit the server?
//! * The Minecraft server itself (`mcserver`, `mcprocess`, `modrinth`, `mcbackup`,
//!   `mcplayers`, `mcstats`, `motd`) lives in the `mccp-core` crate, shared with the
//!   standalone server app; it is re-exported here under the same names.
//! * [`release`]: the app's own releases: the signing key ([`keygen`]) and
//!   publishing a version into the site's `app/` folder ([`release()`]).
//! * [`site_settings`]: the owner's message and name (`mock/site.json`), written into the catalog.
//! * [`mc_buddies`]: which buddy each friend has, for a mod on that server.
//! * [`mc_friends`]: which friends belong on the Minecraft server's whitelist.
//! * [`mojang`]: whose Minecraft account a name is.
//! * [`pictures`]: stall pictures drawn from words, by OpenAI with the owner's key.
//! * [`table`]: Igloo 21's friends' table.
//! * [`inbox`]: install outcomes and reports friends' apps post to the server.
//! * [`help`]: friends asking for remote help ("Request help") right now.
//! * [`help_history`]: the help sessions that are over, and the owner's notes.
//! * [`uploads`]: files friends send ("Send files").
//! * [`block`]: the install ids and addresses the owner blocked on the Usage page.
//! * [`server`]: a small built-in web server for the site folder (what the
//!   Cloudflare Tunnel points at), with a strict allowlist of URLs.
//!
//! Everything here is a plain function over folders, with progress reported
//! through a callback, so both the command line and the visual editor can drive it.

pub mod access;
pub mod accounts;
pub mod block;
pub mod botpanel;
pub mod buddies;
pub mod changelog;
pub mod community;
pub mod desk;
pub mod diag;
pub mod discord;
pub mod discord_login;
mod dues;
pub mod error;
pub mod gamenight;
pub mod hands;
pub mod health;
pub mod hidden;
pub mod help;
pub mod help_history;
mod host;
pub mod holdem;
pub mod inbox;
pub mod local_page;
pub mod mc_buddies;
pub mod mc_friends;
pub mod mcsync;
pub mod minecraft;
pub mod music;
pub mod mojang;
mod night;
pub mod pack_details;
pub mod pictures;
pub mod picks;
pub mod playtest;
pub mod previews;
mod pot;
pub mod pretend;
pub mod prism_sync;
pub mod open_games;
pub mod private;
pub mod publish;
pub mod release;
pub mod rooms;
pub mod scan;
mod secret;
pub mod scenery;
pub mod server;
pub mod site_settings;
pub mod stall;
pub mod table;
pub mod talk;
pub mod uploads;
pub mod usage;
pub mod village;
pub mod visits;
pub mod workspace;

// The Minecraft server tools, shared with the standalone app (see `mccp-core`).
pub use mccp_core::{mcbackup, mcplayers, mcprocess, mcserver, mcstats, modconfig, modrinth, motd};

pub use banada_core::manifest::{Detection, Location, LocationKind, Manifest};
pub use error::{AdminError, Result};
pub use publish::{
    check, content_key_path, plan, prune, publish, publish_with, sign_site, unpublish, Bump, CheckReport, PackPlan, PackReport, PackState, PackStatus,
    PublishOptions, PublishReport, LEGACY_GAMES_STUB_SCHEMA,
};
pub use scan::{
    check_experience, check_locations, default_kind, is_server_address, scan, scan_cached, DetectOrder, Event, GameConfig, HashCache, LocationConfig,
    PackConfig, Problem, ScannedPack, Severity, Store,
};
pub use banada_core::catalog::Experience;
pub use minecraft::{import_export, preview_export, ExportPreview, ImportReport, MINECRAFT_FOLDER};
pub use release::{keygen, read_key, release, ReleaseOptions, ReleaseReport};
pub use server::{start as start_server, ClientInfo, OnRequest, RequestLog, ServerHandle, ServerOptions};
pub use workspace::{
    add_folder, add_location, add_paths, delete_folder, delete_game, delete_location, delete_pack, load_games, read_tree,
    remove_file, rename_folder, rename_game, rename_location, save_game, save_pack, set_location, CopyProgress,
    DirNode, FileItem, GameDoc, PackDoc, PackTree, Workspace,
};

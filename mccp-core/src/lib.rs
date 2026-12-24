//! A Minecraft server folder and the server running in it, with no UI.
//!
//! Shared by the standalone server app (Banada Panel, `banada-panel`) and the Banada admin tool,
//! through the Server panel in `mccp-panel`. Nothing here knows about
//! Banada: no site, keys, accounts or packs.
//!
//! Modules:
//! * [`mcserver`]: read the server folder (loader, versions, EULA,
//!   `server.properties`) and its mods, and turn mods off and on.
//! * [`mcprocess`]: run that server: Java, the command line, the process and its console.
//! * [`modconfig`]: the mods' config files: find, match to mods, edit in place, back up, restore.
//! * [`modrinth`]: update the server's mods from Modrinth and search for new ones.
//! * [`mcbackup`]: the server's world backups (zip, list, restore) and crash reports.
//! * [`mcfriends`]: keep friends another program asks for on the whitelist.
//! * [`mchelper`]: a restart asked for from outside, and the answer to it.
//! * [`mcping`]: ask any server whether it is up and how many are playing.
//! * [`mcplayers`]: who is online, the whitelist, operators and bans, and their commands.
//! * [`mcstats`]: the server process's memory and CPU, the local clock, the TPS command.
//! * [`motd`]: the server-list message's `§` codes as styled pieces.
//! * [`time`]: UTC dates for file names and messages.

pub mod error;
pub mod mcactions;
pub mod mcask;
pub mod mcbackup;
pub mod mccreate;
pub mod mcupdate;
pub mod mcfriends;
pub mod mcnotes;
pub mod mchelper;
pub mod mcping;
pub mod mcplayers;
pub mod mcprocess;
pub mod mcserver;
pub mod mcstats;
pub mod modconfig;
pub mod modrinth;
pub mod motd;
pub mod time;

pub use error::{Error, Result};

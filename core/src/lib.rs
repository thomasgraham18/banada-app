//! Shared logic for Banada: catalog and manifest types, detection, install,
//! downloads, app updates, Minecraft (Prism) instances.

pub mod account;
pub mod appdirs;
pub mod aura;
pub mod blackjack;
pub mod buddy;
pub mod catalog;
pub mod detect;
pub mod doorbell;
pub mod error;
pub mod fetch;
pub mod gamenight_result;
pub mod hands;
pub mod holdem;
pub mod identity;
pub mod install;
pub mod jam;
pub mod loopback;
pub mod manifest;
pub mod minecraft;
pub mod music;
pub mod net;
pub mod paths;
pub mod pc;
pub mod pc_card;
pub mod prism_setup;
pub mod quiz;
pub mod receipt;
pub mod remote_help;
pub mod rooms;
pub mod seal;
pub mod seerr;
pub mod song;
pub mod signed;
pub mod space;
pub mod trace;
pub mod table;
pub mod uninstall;
pub mod update;
pub mod upload;
pub mod verify;
pub mod village;
pub mod voice;
pub mod visit;
pub mod winutil;

pub use error::{Error, Result};

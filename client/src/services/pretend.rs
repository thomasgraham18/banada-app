//! This run is a pretend friend's (`banada_core::pretend`, where the locks
//! are). Everything that would reach past its folder asks [`on`] first: the
//! tray, start with Windows, updates, pop-ups, Discord, the music and game
//! watches, Request help, Prism, game folders and Downloads.

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use banada_core::pretend::{self, Pretend};

static PRETEND: OnceLock<(PathBuf, Pretend)> = OnceLock::new();

/// First thing in `main`, before anything is read or written. `Err`: a
/// pretend friend was asked for and can't be had, so Banada must quit.
pub fn start() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args_os().collect();
    match pretend::ask(
        &args,
        dirs::config_dir().as_deref(),
        dirs::data_local_dir().as_deref(),
    ) {
        None => Ok(()),
        Some(Err(why)) => Err(why),
        Some(Ok(found)) => {
            // Both only ever change how this run's made-up buddy looks.
            if let Some(chosen) = found.1.chosen {
                if chosen.alien {
                    banada_core::buddy::pretend_alien(chosen.species);
                }
                if chosen.starborn {
                    banada_ui::look::pretend_look(chosen.species, chosen.look);
                }
                if let Some(branch) = chosen.branch {
                    banada_core::ranks::pretend_branch(chosen.species, branch);
                }
            }
            let _ = PRETEND.set(found);
            Ok(())
        }
    }
}

pub fn get() -> Option<&'static Pretend> {
    PRETEND.get().map(|(_, p)| p)
}

pub fn on() -> bool {
    PRETEND.get().is_some()
}

/// Its data folder, which is all of this run's world.
pub fn folder() -> Option<&'static Path> {
    PRETEND.get().map(|(f, _)| f.as_path())
}

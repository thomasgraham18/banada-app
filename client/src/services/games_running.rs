//! The game running on this PC, for the player's Discord profile
//! (`shell::discord_activity`). A thread of its own looks every 15 s, and only
//! while the opt-in is on and Banada is shown on Discord; matching is
//! `banada_core::detect::running`. The name goes to Discord on this PC and
//! nowhere else: never to Banada's site, reports or the log.
//!
//! The Mods page keeps a second watch, for the games its packs are in
//! (`watch_packs`): what that finds only counts towards the buddy's growth.

use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    detect::{
        running::{self, Game, Modded},
        steam,
    },
    receipt,
};

use super::{dirs, processes};

/// How often to look.
const LOOK: Duration = Duration::from_secs(15);

struct Watch {
    /// The mod packs looked for (id, name, game); `None`: any game.
    packs: Option<Vec<Pack>>,
    /// Dropping it ends the thread.
    _stop: Sender<()>,
    /// Of this thread only: a slow one can't talk into a later one's.
    found: Arc<Mutex<Option<Game>>>,
}

/// An installed mod pack: its id, its name and its game's name.
pub type Pack = (String, String, String);

#[derive(Default)]
pub struct GameWatch {
    watch: Option<Watch>,
}

impl GameWatch {
    /// Look, or stop looking. Cheap to call every frame. `wake` makes what is
    /// called when another game runs than before.
    pub fn watch(&mut self, on: bool, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        self.start(on, None, wake);
    }

    /// Look only for the games these mod packs are in; `game` then carries a
    /// pack's name. This is for the buddy's growth and stays on this PC: it
    /// never goes to Discord.
    pub fn watch_packs(&mut self, packs: Vec<Pack>, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        self.start(!packs.is_empty(), Some(packs), wake);
    }

    fn start(
        &mut self,
        on: bool,
        packs: Option<Vec<Pack>>,
        wake: impl FnOnce() -> Box<dyn Fn() + Send>,
    ) {
        // A test run doesn't look through whoever's PC it runs on.
        if !on || cfg!(feature = "ui-testing") || super::pretend::on() {
            self.watch = None;
        } else if self.watch.as_ref().is_none_or(|w| w.packs != packs) {
            let (stop, stopped) = mpsc::channel();
            let found = Arc::new(Mutex::new(None));
            let (tell, wake, wanted) = (found.clone(), wake(), packs.clone());
            let _ = thread::Builder::new()
                .name("games".into())
                .spawn(move || run(&stopped, wanted.as_deref(), &tell, &*wake));
            self.watch = Some(Watch {
                packs,
                _stop: stop,
                found,
            });
        }
    }

    /// The game being played, as last seen.
    pub fn game(&self) -> Option<Game> {
        self.watch
            .as_ref()?
            .found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The packs with the folders their install records name.
fn modded(packs: &[Pack]) -> Vec<Modded> {
    let data = dirs::data_dir();
    packs
        .iter()
        .map(|(id, pack, game)| {
            let receipt = data
                .as_ref()
                .ok()
                .and_then(|d| receipt::load(d, id).ok().flatten());
            let folders = receipt
                .iter()
                .flat_map(|r| r.locations.values())
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            Modded {
                pack: pack.clone(),
                game: game.clone(),
                folders,
            }
        })
        .collect()
}

fn run(
    stopped: &Receiver<()>,
    packs: Option<&[Pack]>,
    found: &Mutex<Option<Game>>,
    wake: &dyn Fn(),
) {
    let epic =
        PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into()))
            .join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let mut before: Option<Game> = None;
    loop {
        // Read afresh each time: games come and go.
        let mut installed = running::installed(steam::steam_path().as_deref(), &epic);
        if let Some(packs) = packs {
            installed = running::modded(&installed, &modded(packs));
        }
        let programs = processes::paths();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let game = running::pick(
            before.as_ref(),
            &running::running(&programs, &installed),
            now,
        );
        if game != before {
            before.clone_from(&game);
            *found.lock().unwrap_or_else(PoisonError::into_inner) = game;
            wake();
        }
        if stopped.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

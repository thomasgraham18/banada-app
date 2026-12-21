//! The game running on this PC, for the player's Discord profile
//! (`shell::discord_activity`). A thread of its own looks every 15 s, and only
//! while the opt-in is on and Banada is shown on Discord; matching is
//! `banada_core::detect::running`. The name goes to Discord on this PC and
//! nowhere else: never to Banada's site, reports or the log.

use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::detect::{
    running::{self, Game},
    steam,
};

use super::processes;

/// How often to look.
const LOOK: Duration = Duration::from_secs(15);

struct Watch {
    /// Dropping it ends the thread.
    _stop: Sender<()>,
    /// Of this thread only: a slow one can't talk into a later one's.
    found: Arc<Mutex<Option<Game>>>,
}

#[derive(Default)]
pub struct GameWatch {
    watch: Option<Watch>,
}

impl GameWatch {
    /// Look, or stop looking. Cheap to call every frame. `wake` makes what is
    /// called when another game runs than before.
    pub fn watch(&mut self, on: bool, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        // A test run doesn't look through whoever's PC it runs on.
        if !on || cfg!(feature = "ui-testing") {
            self.watch = None;
        } else if self.watch.is_none() {
            let (stop, stopped) = mpsc::channel();
            let found = Arc::new(Mutex::new(None));
            let (tell, wake) = (found.clone(), wake());
            let _ = thread::Builder::new().name("games".into()).spawn(move || run(&stopped, &tell, &*wake));
            self.watch = Some(Watch { _stop: stop, found });
        }
    }

    /// The game being played, as last seen.
    pub fn game(&self) -> Option<Game> {
        self.watch.as_ref()?.found.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

fn run(stopped: &Receiver<()>, found: &Mutex<Option<Game>>, wake: &dyn Fn()) {
    let epic = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into()))
        .join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let mut before: Option<Game> = None;
    loop {
        // Read afresh each time: games come and go.
        let installed = running::installed(steam::steam_path().as_deref(), &epic);
        let programs = processes::paths();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let game = running::pick(before.as_ref(), &running::running(&programs, &installed), now);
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

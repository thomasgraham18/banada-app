//! Is one of the packs being played right now? Prism starts the game itself
//! (also without Banada), so this looks for the game's own Java: Prism gives
//! it the instance's `natives` folder on its command line. Looked at every
//! few seconds on a background thread; nothing is opened or touched.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

use crate::services::processes::{self, Process};

const EVERY: Duration = Duration::from_secs(10);

/// The running Javas, as last seen.
#[derive(Default)]
pub struct Games {
    seen: Vec<Process>,
    looking: Option<Receiver<Vec<Process>>>,
    next: Option<Instant>,
}

impl Games {
    /// A made-up game in this instance folder, or none, for the screen tests.
    #[cfg(any(test, feature = "ui-testing"))]
    pub fn pretend(&mut self, folder: Option<&str>) {
        self.seen = folder.map(|f| Process { command_line: format!("/{f}/natives"), started: 0 }).into_iter().collect();
    }

    /// Since when (Unix seconds) the game in this instance folder runs.
    pub fn since(&self, folder: &str) -> Option<u64> {
        self.seen.iter().find(|p| is_game_in(&p.command_line, folder)).map(|p| p.started)
    }

    /// Every frame: take in the last look, and look again when it's time.
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.looking {
            match rx.try_recv() {
                Ok(seen) => self.seen = seen,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {}
            }
            self.looking = None;
            self.next = Some(Instant::now() + EVERY);
        }
        if let Some(wait) = self.next.and_then(|at| at.checked_duration_since(Instant::now())) {
            ctx.request_repaint_after(wait);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(processes::list(&["javaw.exe", "java.exe"]));
            ctx.request_repaint();
        });
        self.looking = Some(rx);
    }
}

/// `-Djava.library.path=C:/…/instances/<folder>/natives`
fn is_game_in(command_line: &str, folder: &str) -> bool {
    let line = command_line.replace('\\', "/").to_lowercase();
    line.contains(&format!("/{}/natives", folder.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own_game_only() {
        let line = r#""C:\Java\bin\javaw.exe" -Xmx8192m "-Djava.library.path=C:/Users/me/AppData/Roaming/PrismLauncher/instances/Banada-pack/natives" -cp x.jar org.prismlauncher.EntryPoint"#;
        assert!(is_game_in(line, "Banada-pack"));
        assert!(is_game_in(&line.replace('/', "\\"), "banada-PACK"));
        assert!(!is_game_in(line, "Banada-pack-2"));
        assert!(!is_game_in(line, "pack"));
        // The pack's server or a tool working in its folder isn't the game.
        assert!(!is_game_in(r"java -jar C:\instances\Banada-pack\tool.jar", "Banada-pack"));
    }
}

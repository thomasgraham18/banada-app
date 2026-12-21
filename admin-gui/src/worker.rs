//! The background thread that does all disk and network work, so the window
//! never freezes while hashing or copying large mod files.
//!
//! The UI sends *jobs* (closures) and receives *events*. A job runs on the
//! worker thread with a `Ctx` that can read the workspace, reuse hashes, and
//! send progress events back. Every job ends with exactly one `Idle` event.

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

use banada_admin::{
    workspace::{load_games, read_tree, GameDoc, PackTree, Workspace},
    AdminError, Bump, HashCache, PackPlan,
};
use banada_core::net::Server;
use eframe::egui;

/// What the worker tells the UI.
pub enum Event {
    /// Everything on disk, freshly read.
    Loaded {
        games: Vec<GameDoc>,
        plans: Vec<PackPlan>,
    },
    /// One pack's folder tree, freshly read.
    Tree { pack_id: String, tree: PackTree },
    /// A progress line for the status area.
    Progress(String),
    /// A job finished with a message to show.
    Done(String),
    /// A job failed; the text says what to fix.
    Failed(String),
    /// The job queue is empty again.
    Idle,
    /// What the public address answered.
    Tunnel(Tunnel),
    /// A Prism export's contents, read for the Minecraft page (`into`: the
    /// pack it would replace).
    ExportPreview {
        zip: std::path::PathBuf,
        preview: Box<banada_admin::ExportPreview>,
        into: Option<String>,
    },
}

/// What the public address (the tunnel to this PC) says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tunnel {
    /// It serves a pack list the app can read.
    Up,
    /// It answers, but there is no pack list yet (nothing published in this format).
    NotPublished,
    /// It doesn't answer, or answers with an error.
    Down,
}

impl Tunnel {
    pub fn of(result: &Result<banada_core::catalog::Catalog, banada_core::Error>) -> Tunnel {
        match result {
            Ok(_) => Tunnel::Up,
            // Access control is on and the admin tool sends no approved id:
            // the site answered, so the tunnel works.
            Err(banada_core::Error::NotApproved) => Tunnel::Up,
            // A 404 means the server is reachable but has no catalog.json yet.
            Err(banada_core::Error::Network { message, .. }) if message.contains("404") => Tunnel::NotPublished,
            Err(_) => Tunnel::Down,
        }
    }
}

pub type Job = Box<dyn FnOnce(&Ctx) -> Result<String, AdminError> + Send>;

/// What a running job can use.
pub struct Ctx {
    pub ws: Workspace,
    pub cache: HashCache,
    pub base_url: String,
    events: Sender<Event>,
    egui: egui::Context,
    /// Wakes the public address check (after publishing).
    recheck: Sender<()>,
}

impl Ctx {
    pub fn send(&self, event: Event) {
        let _ = self.events.send(event);
        self.egui.request_repaint();
    }

    pub fn progress(&self, text: impl Into<String>) {
        self.send(Event::Progress(text.into()));
    }

    /// The owner's content key, which every change to the site is signed
    /// with (apps from 0.3.0 refuse unsigned pack lists).
    pub fn content_key(&self) -> Result<ed25519_dalek::SigningKey, AdminError> {
        let path = banada_admin::content_key_path()
            .ok_or_else(|| AdminError::Invalid("Can't find your user folder to look for the content key.".into()))?;
        if !path.is_file() {
            return Err(AdminError::Invalid(format!(
                "The content signing key isn't at {}. Copy it back from your backup, then publish again.",
                path.display()
            )));
        }
        banada_admin::read_key(&path)
    }

    /// Sign what the admin tool just wrote to the site (`written`), after
    /// checking every other file still carries a valid signature. With
    /// nothing written, this checks the site before changing it.
    pub fn sign(&self, written: &[std::path::PathBuf]) -> Result<(), AdminError> {
        let key = self.content_key()?;
        banada_admin::sign_site(&self.ws.site(), &key, written)?;
        Ok(())
    }

    /// Check the public address again now (it changes when a publish writes
    /// the pack list), instead of waiting for the next regular check.
    pub fn recheck_tunnel(&self) {
        let _ = self.recheck.send(());
    }

    /// Re-read every game and pack and work out what is live, modified or draft.
    pub fn reload(&self) -> Result<(), AdminError> {
        let mock = self.ws.mock();
        let games = load_games(&mock)?;
        // An empty workspace has nothing to plan (and `plan` rejects "no packs").
        let plans = if games.iter().all(|g| g.packs.is_empty()) {
            Vec::new()
        } else {
            banada_admin::plan(&mock, &self.ws.site(), Bump::Patch, &self.cache, &|event| {
                if let banada_admin::Event::Hashing { file, .. } = event {
                    self.progress(format!("hashing {file}"));
                }
            })?
        };
        self.send(Event::Loaded { games, plans });
        Ok(())
    }

    /// Re-read one pack's tree for the builder.
    pub fn send_tree(&self, game: &str, pack: &str) -> Result<(), AdminError> {
        let dir = self.ws.mock().join(game).join(pack);
        self.send(Event::Tree {
            pack_id: pack.to_owned(),
            tree: read_tree(&dir)?,
        });
        Ok(())
    }
}

pub struct Handle {
    pub jobs: Sender<Job>,
    pub events: Receiver<Event>,
}

pub fn spawn(ws: Workspace, base_url: String, egui: egui::Context) -> Handle {
    let (job_tx, job_rx) = mpsc::channel::<Job>();
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let (recheck_tx, recheck_rx) = mpsc::channel::<()>();

    // Is the public server reachable? Checked now and then, on its own thread.
    {
        let tx = event_tx.clone();
        let egui = egui.clone();
        let base = base_url.clone();
        thread::Builder::new()
            .name("tunnel-check".into())
            .spawn(move || loop {
                let state = Tunnel::of(&Server::new(&base).and_then(|s| s.fetch_catalog()));
                if tx.send(Event::Tunnel(state)).is_err() {
                    return; // the window is gone
                }
                egui.request_repaint();
                // Every 30 seconds, or right away when asked.
                match recheck_rx.recv_timeout(Duration::from_secs(30)) {
                    Ok(()) => while recheck_rx.try_recv().is_ok() {},
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(Duration::from_secs(30)),
                }
            })
            .expect("could not start the tunnel check thread");
    }

    let ctx = Ctx {
        ws,
        cache: HashCache::default(),
        base_url,
        events: event_tx,
        egui,
        recheck: recheck_tx,
    };
    thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            for job in job_rx {
                // A bug in a job must not leave the UI stuck on "working...".
                match catch_unwind(AssertUnwindSafe(|| job(&ctx))) {
                    Ok(Ok(message)) if !message.is_empty() => ctx.send(Event::Done(message)),
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => ctx.send(Event::Failed(e.to_string())),
                    Err(_) => ctx.send(Event::Failed(
                        "something unexpected went wrong inside the admin tool".into(),
                    )),
                }
                ctx.send(Event::Idle);
            }
        })
        .expect("could not start the worker thread");

    Handle {
        jobs: job_tx,
        events: event_rx,
    }
}

#[cfg(test)]
mod tests {
    use super::Tunnel;
    use banada_core::Error;

    fn net(message: &str) -> Result<banada_core::catalog::Catalog, Error> {
        Err(Error::Network { url: "u".into(), message: message.into() })
    }

    #[test]
    fn the_tunnel_light_tells_not_published_from_down() {
        let catalog = banada_core::catalog::Catalog::parse(br#"{"schema_version":1,"entries":[]}"#);
        assert_eq!(Tunnel::of(&catalog), Tunnel::Up);
        assert_eq!(Tunnel::of(&net("HTTP status client error (404 Not Found) for url")), Tunnel::NotPublished);
        assert_eq!(Tunnel::of(&net("HTTP status server error (502 Bad Gateway) for url")), Tunnel::Down);
        assert_eq!(Tunnel::of(&net("connection refused")), Tunnel::Down);
        assert_eq!(Tunnel::of(&Err(banada_core::Error::NotApproved)), Tunnel::Up);
    }
}

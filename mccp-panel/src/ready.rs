//! "Tell me when they're ready": when mods block a Minecraft update, look at
//! Modrinth again now and then until they have caught up. The wish is kept in
//! the settings, so it outlives the app being closed.

use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use mccp_core::{
    mcserver,
    mcupdate::{self, Fit},
};
use serde::{Deserialize, Serialize};

use crate::{McServerUi, Settings};

/// Seconds between two looks, and before another try after a failed one.
const EVERY: u64 = 6 * 3600;
const AGAIN: Duration = Duration::from_secs(3600);

/// The wish, and what the last look found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyAsk {
    pub server: PathBuf,
    /// The version the server should move to.
    pub minecraft: String,
    /// When the mods were last looked at, in seconds since 1970.
    #[serde(default)]
    pub checked: u64,
    #[serde(default)]
    pub ready: bool,
    /// The mods still not ready.
    #[serde(default)]
    pub waiting: Vec<String>,
}

/// One look: the server's own version now, and the mods that are not ready.
type Found = Result<(Option<String>, Vec<String>), String>;

#[derive(Default)]
pub(crate) struct ReadyUi {
    rx: Option<(ReadyAsk, Receiver<Found>)>,
    failed: Option<Instant>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl ReadyAsk {
    /// Wish for `minecraft`, `waiting` being what was just found not ready.
    pub(crate) fn new(server: PathBuf, minecraft: String, waiting: Vec<String>) -> Self {
        ReadyAsk { server, minecraft, checked: now(), ready: waiting.is_empty(), waiting }
    }

    fn due(&self, now: u64) -> bool {
        !self.ready && now.saturating_sub(self.checked) >= EVERY
    }
}

/// The version every mod is now ready for, to show wherever the app likes.
pub fn update_ready(s: &Settings) -> Option<&str> {
    s.ready.as_ref().filter(|r| r.ready && Some(&r.server) == s.server.as_ref()).map(|r| r.minecraft.as_str())
}

pub(crate) fn tick(page: &mut McServerUi, s: &mut Settings) {
    if let Some((asked, rx)) = &page.ready.rx {
        let found = match rx.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the look stopped".to_owned()),
        };
        let asked = asked.clone();
        page.ready.rx = None;
        // The owner may have changed their mind meanwhile.
        if s.ready.as_ref() != Some(&asked) {
            return;
        }
        match found {
            Ok((current, waiting)) => {
                page.ready.failed = None;
                if current.as_deref() == Some(asked.minecraft.as_str()) {
                    s.ready = None;
                } else {
                    s.ready = Some(ReadyAsk::new(asked.server, asked.minecraft, waiting));
                }
                page.settings_changed = true;
            }
            Err(e) => {
                crate::log::error(format!("couldn't look whether the mods are ready: {e}"));
                page.ready.failed = Some(Instant::now());
            }
        }
        return;
    }
    let Some(ask) = &s.ready else { return };
    if Some(&ask.server) != s.server.as_ref() {
        return;
    }
    // Moved there since: the wish has come true.
    if page.info().is_some_and(|i| i.folder == ask.server && i.minecraft_version.as_ref() == Some(&ask.minecraft)) {
        s.ready = None;
        page.settings_changed = true;
        return;
    }
    if !ask.due(now()) || page.ready.failed.is_some_and(|t| t.elapsed() < AGAIN) {
        return;
    }
    let ask = ask.clone();
    let (tx, rx) = mpsc::channel();
    let egui = page.egui.clone();
    let asked = ask.clone();
    std::thread::spawn(move || {
        let _ = tx.send(look(&asked));
        egui.request_repaint();
    });
    page.ready.rx = Some((ask, rx));
}

/// The same question "Update Minecraft" asks.
fn look(ask: &ReadyAsk) -> Found {
    let info = mcserver::detect(&ask.server).map_err(|e| e.to_string())?;
    let fits = mcupdate::check(&ask.server, info.loader, &ask.minecraft).map_err(|e| e.to_string())?;
    let waiting = fits.into_iter().filter(|m| m.fit == Fit::NotReady).map(|m| m.name).collect();
    Ok((info.minecraft_version, waiting))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_every_few_hours_until_all_are_ready() {
        let mut ask = ReadyAsk::new("server".into(), "26.5".into(), vec!["Some mod".into()]);
        let then = ask.checked;
        assert!(!ask.due(then + EVERY - 1));
        assert!(ask.due(then + EVERY));
        ask.ready = true;
        assert!(!ask.due(then + EVERY));
    }

    #[test]
    fn only_this_server_and_only_when_ready_is_told() {
        let mut s = Settings { server: Some("a".into()), ..Default::default() };
        s.ready = Some(ReadyAsk::new("a".into(), "26.5".into(), vec!["x".into()]));
        assert_eq!(update_ready(&s), None);
        s.ready = Some(ReadyAsk::new("a".into(), "26.5".into(), Vec::new()));
        assert_eq!(update_ready(&s), Some("26.5"));
        s.server = Some("b".into());
        assert_eq!(update_ready(&s), None);
    }
}

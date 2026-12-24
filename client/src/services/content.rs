//! Checking the server for new content (packs, files): `catalog.json`, a
//! moment after the app opens, every 15 minutes while it's open (unless
//! turned off in Settings) and on "Check now". Each feature works out its
//! own updates from the catalog (`Feature::catalog_changed`); this service
//! only fetches it and says how the last check went.
//!
//! The server is often off (it runs on the owner's PC), so a failed check
//! is quiet: no popup, no notification, just "Server offline · last
//! checked 14:05" where the status is shown. The next check simply tries
//! again.
//!
//! This is separate from Banada's own app updates (`updates.rs`): those
//! have the banner at the top; content updates show on Home.

use std::{
    collections::BTreeMap,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    buddy::{Buddy, Picks},
    catalog::Catalog,
    Error,
};

use super::log;
use crate::features::ContentUpdate;

/// How often the catalog is checked while the app is open.
pub const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);
/// The same while the site's doorbell works (`services::doorbell`): it rings
/// when there is something new, so this is only a back-up.
pub const CHECK_EVERY_LISTENING: Duration = Duration::from_secs(3 * 60 * 60);
/// The features load their own lists at startup; the first check comes a
/// little later.
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(5);

/// How the last check went, for the status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    NotChecked,
    /// The server answered at this local time ("HH:MM").
    Online {
        at: String,
    },
    /// The server didn't answer. `last_ok` is when it last did, if ever.
    Offline {
        last_ok: Option<String>,
    },
    /// The server answered with a list that isn't validly signed, or is old.
    Refused,
}

impl Status {
    /// One line for Home and Settings.
    pub fn line(&self) -> String {
        match self {
            Status::NotChecked => "Not checked for new content yet.".into(),
            Status::Online { at } => format!("Checked for new content at {at}."),
            // The lists then show what Banada saw last (`services::server_for_lists`).
            Status::Offline { last_ok: Some(at) } => {
                format!("Server offline · last checked {at}. Installed packs still work.")
            }
            Status::Offline { last_ok: None } => {
                "Server offline · not reached yet. Installed packs still work.".into()
            }
            Status::Refused => {
                "The server's pack list couldn't be trusted, so it wasn't used.".into()
            }
        }
    }
}

/// A check's result: the catalog, and whether it is the saved copy (the
/// server was off) rather than a live one.
type Fetched = Result<(Catalog, bool), Error>;
type Fetch = Arc<dyn Fn() -> Fetched + Send + Sync>;

pub struct ContentChecks {
    fetch: Fetch,
    started: Instant,
    last_check: Option<Instant>,
    tx: Sender<Fetched>,
    rx: Receiver<Fetched>,
    checking: bool,
    status: Status,
    /// The owner's message and name from the newest catalog seen (live or
    /// saved), for Home.
    message: Option<String>,
    owner: Option<String>,
    /// Buddies the owner picked by hand; `None` until a list was seen.
    picks: Option<Picks>,
    /// `CHECK_EVERY`, or `CHECK_EVERY_LISTENING`.
    every: Duration,
    /// The doorbell rang: check as soon as no check runs.
    due: bool,
    /// What this PC may see changed: the same, also with checks turned off.
    must: bool,
}

impl Default for ContentChecks {
    fn default() -> Self {
        Self::with_fetch(Arc::new(|| {
            // The saved copy when the server is off: only for the owner's
            // message (features get live catalogs only).
            let server = super::server_for_lists()?;
            let catalog = server.fetch_catalog()?;
            Ok((catalog, server.served_saved()))
        }))
    }
}

impl ContentChecks {
    fn with_fetch(fetch: Fetch) -> Self {
        let (tx, rx) = mpsc::channel();
        ContentChecks {
            fetch,
            started: Instant::now(),
            last_check: None,
            tx,
            rx,
            checking: false,
            status: Status::NotChecked,
            message: None,
            owner: None,
            picks: None,
            every: CHECK_EVERY,
            due: false,
            must: false,
        }
    }

    #[cfg(test)]
    fn status(&self) -> &Status {
        &self.status
    }

    /// The owner's message to everyone, if the pack list has one.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The owner's first name, if the pack list gives it.
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }

    /// The site didn't answer: the server's PC is off.
    pub fn offline(&self) -> bool {
        matches!(self.status, Status::Offline { .. })
    }

    /// The buddy the owner picked for this player (`key`: their `pick_key`), if any. The outer
    /// `None`: no pack list seen yet, so nothing is known.
    pub fn buddy_pick(&self, key: &str) -> Option<Option<Buddy>> {
        self.picks.as_ref().map(|p| p.get(key).copied())
    }

    pub fn checking(&self) -> bool {
        self.checking
    }

    /// The status line, or "Checking…" while a check runs.
    pub fn line(&self) -> String {
        if self.checking {
            "Checking for new content…".into()
        } else {
            self.status.line()
        }
    }

    /// Check now (the player asked). Does nothing if a check is running.
    pub fn check_now(&mut self, repaint: impl Fn() + Send + 'static) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.last_check = Some(Instant::now());
        log::info("content check: started");
        let (fetch, tx) = (self.fetch.clone(), self.tx.clone());
        thread::spawn(move || {
            // A crash in the check must still end it, or "Checking…" would stay.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fetch()))
                .unwrap_or_else(|_| {
                    crate::services::log::error("content check: stopped unexpectedly");
                    Err(Error::Network {
                        url: "catalog.json".into(),
                        message: "the check stopped unexpectedly".into(),
                    })
                });
            let _ = tx.send(result);
            repaint();
        });
    }

    /// The doorbell works (or stopped working): check less (or as usual).
    pub fn listening(&mut self, yes: bool) {
        self.every = if yes {
            CHECK_EVERY_LISTENING
        } else {
            CHECK_EVERY
        };
    }

    /// The doorbell rang for the pack list: check once nothing else runs.
    /// Only when checks are on (`poll`'s `auto`).
    pub fn check_soon(&mut self) {
        self.due = true;
    }

    /// This PC was just let in (or out): the list it got before no longer
    /// holds. Like `check_soon`, but also with automatic checks off, since the
    /// player did something to ask for it.
    pub fn check_again(&mut self) {
        self.must = true;
    }

    /// Every frame: start a scheduled check, take in a result. Returns a
    /// newly fetched catalog (for the features), and how long until the
    /// next scheduled check (`None` when checks are turned off).
    pub fn poll(
        &mut self,
        auto: bool,
        repaint: impl Fn() + Send + 'static,
    ) -> (Option<Catalog>, Option<Duration>) {
        let next = time_to_next(
            self.started.elapsed(),
            self.last_check.map(|t| t.elapsed()),
            self.every,
        );
        if (auto && (next.is_zero() || (self.due && !self.checking)))
            || (self.must && !self.checking)
        {
            self.due = false;
            // One already running may have asked too early: then this waits.
            self.must &= self.checking;
            self.check_now(repaint);
        }
        self.due &= auto;
        let mut fresh = None;
        while let Ok(result) = self.rx.try_recv() {
            self.checking = false;
            let took = self.last_check.map(|t| t.elapsed()).unwrap_or_default();
            log::info(format!(
                "content check: finished after {}",
                banada_core::trace::secs(took)
            ));
            match result {
                Ok((catalog, saved)) => {
                    self.message = catalog.message().map(str::to_owned);
                    self.owner = catalog.owner.clone().filter(|o| !o.trim().is_empty());
                    self.picks = Some(catalog.buddies.clone());
                    if saved {
                        log::info("content check: server not reached; using the saved pack list");
                        self.status = Status::Offline {
                            last_ok: self.last_ok(),
                        };
                    } else {
                        self.status = Status::Online {
                            at: super::local_time_hm(),
                        };
                        fresh = Some(catalog);
                    }
                }
                Err(e @ Error::ContentRejected(_)) => {
                    log::error(format!("content check: {e}"));
                    self.status = Status::Refused;
                }
                Err(e) => {
                    log::info(format!("content check: server not reached: {e}"));
                    self.status = Status::Offline {
                        last_ok: self.last_ok(),
                    };
                }
            }
        }
        let wait = auto.then(|| if next.is_zero() { self.every } else { next });
        (fresh, wait)
    }

    /// When the server last answered.
    fn last_ok(&self) -> Option<String> {
        match &self.status {
            Status::Online { at } => Some(at.clone()),
            Status::Offline { last_ok } => last_ok.clone(),
            Status::NotChecked | Status::Refused => None,
        }
    }
}

/// How long until the next scheduled check, given how long the app has run
/// and how long ago the last check was (if any).
fn time_to_next(running_for: Duration, since_last: Option<Duration>, every: Duration) -> Duration {
    match since_last {
        None => FIRST_CHECK_AFTER.saturating_sub(running_for),
        Some(since) => every.saturating_sub(since),
    }
}

/// The key an update is remembered under: "<feature>/<entry>".
pub fn announce_key(update: &ContentUpdate) -> String {
    format!("{}/{}", update.feature_id, update.entry_id)
}

/// The updates not yet announced, given what was announced before (key ->
/// version). Each pack's new version is announced once, ever: not again on
/// the next check, nor after a restart. Only a version newer than the one
/// last announced counts, so a server going back and forth says nothing new.
pub fn to_announce<'a>(
    updates: &'a [ContentUpdate],
    announced: &BTreeMap<String, String>,
) -> Vec<&'a ContentUpdate> {
    updates
        .iter()
        .filter(|u| match announced.get(&announce_key(u)) {
            Some(before) => crate::features::is_newer(&u.available_version, before),
            None => true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn update(feature: &'static str, id: &str, version: &str) -> ContentUpdate {
        ContentUpdate {
            feature_id: feature,
            entry_id: id.into(),
            name: id.into(),
            installed_version: "1.0.0".into(),
            available_version: version.into(),
            download_bytes: None,
            summary: String::new(),
            notes: None,
            action: "Update".into(),
            problem: None,
            busy: None,
        }
    }

    #[test]
    fn each_new_version_is_announced_once() {
        let mut announced = BTreeMap::new();
        let first = [
            update("mods", "a", "1.1.0"),
            update("downloads", "a", "2.0.0"),
        ];
        let due: Vec<String> = to_announce(&first, &announced)
            .iter()
            .map(|u| announce_key(u))
            .collect();
        assert_eq!(due, ["mods/a", "downloads/a"]);
        for u in &first {
            announced.insert(announce_key(u), u.available_version.clone());
        }
        // The next check finds the same versions: nothing new to say.
        assert!(to_announce(&first, &announced).is_empty());
        // A newer version of one pack is announced again.
        let later = [
            update("mods", "a", "1.2.0"),
            update("downloads", "a", "2.0.0"),
        ];
        let due: Vec<&str> = to_announce(&later, &announced)
            .iter()
            .map(|u| u.entry_id.as_str())
            .collect();
        assert_eq!(due, ["a"]);
        assert_eq!(to_announce(&later, &announced)[0].feature_id, "mods");
    }

    #[test]
    fn a_version_rolled_back_and_forward_again_is_not_announced_twice() {
        let mut announced = BTreeMap::new();
        announced.insert("mods/a".to_string(), "1.2.0".to_string());
        // Back to 1.1.0 (still newer than what's installed), then 1.2.0 again.
        assert!(to_announce(&[update("mods", "a", "1.1.0")], &announced).is_empty());
        assert!(to_announce(&[update("mods", "a", "1.2.0")], &announced).is_empty());
        assert_eq!(
            to_announce(&[update("mods", "a", "1.3.0")], &announced).len(),
            1
        );
    }

    #[test]
    fn a_check_that_crashes_still_ends() {
        let mut checks = ContentChecks::with_fetch(Arc::new(|| panic!("boom")));
        assert!(check(&mut checks).is_none());
        assert_eq!(checks.status(), &Status::Offline { last_ok: None });
    }

    #[test]
    fn checks_are_scheduled_after_start_then_every_15_minutes() {
        assert_eq!(
            time_to_next(Duration::ZERO, None, CHECK_EVERY),
            FIRST_CHECK_AFTER
        );
        assert!(time_to_next(Duration::from_secs(60), None, CHECK_EVERY).is_zero());
        assert_eq!(
            time_to_next(
                Duration::from_secs(600),
                Some(Duration::from_secs(60)),
                CHECK_EVERY
            ),
            CHECK_EVERY - Duration::from_secs(60)
        );
        assert!(time_to_next(Duration::ZERO, Some(CHECK_EVERY), CHECK_EVERY).is_zero());
    }

    /// Run one check to its end with a fake server.
    fn check(checks: &mut ContentChecks) -> Option<Catalog> {
        checks.check_now(|| {});
        for _ in 0..200 {
            let (fresh, _) = checks.poll(false, || {});
            if !checks.checking() {
                return fresh;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("the check never finished");
    }

    #[test]
    fn an_offline_server_is_quiet_and_remembers_the_last_good_check() {
        let online = Arc::new(AtomicBool::new(true));
        let flag = online.clone();
        let mut checks = ContentChecks::with_fetch(Arc::new(move || {
            if flag.load(Ordering::Relaxed) {
                Ok((
                    Catalog::parse(br#"{"schema_version":1,"entries":[],"message":"Friday"}"#)?,
                    false,
                ))
            } else {
                Err(Error::Network {
                    url: "catalog.json".into(),
                    message: "refused".into(),
                })
            }
        }));
        assert_eq!(checks.status(), &Status::NotChecked);

        online.store(false, Ordering::Relaxed);
        assert!(check(&mut checks).is_none());
        assert_eq!(checks.status(), &Status::Offline { last_ok: None });

        online.store(true, Ordering::Relaxed);
        assert!(check(&mut checks).is_some());
        assert_eq!(checks.message(), Some("Friday"));
        let Status::Online { at } = checks.status().clone() else {
            panic!("{:?}", checks.status())
        };

        // Offline again: no catalog, and the time of the last good check stays.
        online.store(false, Ordering::Relaxed);
        assert!(check(&mut checks).is_none());
        assert_eq!(
            checks.status(),
            &Status::Offline {
                last_ok: Some(at.clone())
            }
        );
        assert_eq!(
            checks.status().line(),
            format!("Server offline · last checked {at}. Installed packs still work.")
        );
    }

    #[test]
    fn turned_off_means_no_scheduled_checks() {
        let mut checks = ContentChecks::with_fetch(Arc::new(|| panic!("must not check")));
        checks.started = Instant::now() - Duration::from_secs(3600);
        let (fresh, wait) = checks.poll(false, || {});
        assert!(fresh.is_none() && wait.is_none());
        assert!(!checks.checking());
    }
}

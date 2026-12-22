//! Friends another program asks for on the whitelist (`mccp_core::mcfriends`),
//! applied by this panel to the server it runs: just before it starts, and
//! every few seconds while it is running. A folder nobody else writes to is
//! never touched.

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use mccp_core::{
    mcfriends::{self, HandEvent},
    mcplayers::{self, Action},
    mcprocess::{ServerProcess, Source, State},
    mcserver::Properties,
};

use super::McServerUi;

const EVERY: Duration = Duration::from_secs(3);
/// After a whitelist command the server writes its file itself: leave it be.
const QUIET: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct FriendsUi {
    /// The console line read up to.
    seq: u64,
    /// Typed changes not applied yet.
    events: Vec<HandEvent>,
    quiet_until: Option<Instant>,
    next: Option<Instant>,
    /// Why the last pass did nothing, for the Players tab.
    pub problem: Option<String>,
}

impl FriendsUi {
    /// A new process: its console starts over.
    pub(super) fn reset(&mut self) {
        self.seq = 0;
        self.quiet_until = None;
        self.next = None;
    }

    /// Do a pass at the next frame.
    pub(super) fn soon(&mut self) {
        self.next = None;
    }
}

/// With online mode off anybody can use any name, so nobody is added.
pub(super) fn online_mode(page: &McServerUi) -> bool {
    page.info()
        .and_then(|i| i.properties.as_ref())
        .and_then(|p| p.get("online-mode"))
        .is_none_or(|v| !v.trim().eq_ignore_ascii_case("false"))
}

/// One pass; says which names changed.
fn apply(page: &mut McServerUi, folder: &Path) -> mcfriends::Changes {
    match mcfriends::apply(folder, &page.friends.events, online_mode(page)) {
        Ok(changes) => {
            page.friends.events.clear();
            page.friends.problem = None;
            for name in &changes.added {
                crate::log::info(format!("whitelisted {name}, a friend from Banada"));
            }
            for name in &changes.removed {
                crate::log::info(format!("took {name} off the whitelist: no longer a friend in Banada"));
            }
            if !changes.added.is_empty() || !changes.removed.is_empty() {
                page.players.reread();
            }
            changes
        }
        Err(e) => {
            if page.friends.problem.as_ref() != Some(&e) {
                crate::log::error(format!("friends' whitelist: {e}"));
                page.friends.problem = Some(e);
            }
            Default::default()
        }
    }
}

/// Before the process is spawned, so somebody removed meanwhile never gets in.
pub(super) fn before_start(page: &mut McServerUi, folder: &Path) {
    apply(page, folder);
}

/// Make the running server take up a changed list, and put out whoever left it.
fn reload(p: &ServerProcess, folder: &Path, removed: &[String]) {
    let _ = p.send("whitelist reload");
    // Read now: `whitelist on` may have been typed since the folder was.
    let whitelist_on = fs::read(folder.join("server.properties"))
        .ok()
        .is_some_and(|b| Properties::parse(&String::from_utf8_lossy(&b)).get("white-list").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")));
    // Whether or not they seem to be on: kicking somebody absent does nothing.
    for name in removed.iter().filter(|_| whitelist_on) {
        if let Some(command) = mcplayers::command(Action::Kick, name) {
            let _ = p.send(&command);
        }
    }
}

/// Each frame.
pub(super) fn tick(page: &mut McServerUi, folder: &Path) {
    let Some(p) = &page.process else { return };
    for line in p.with_console(|c| c.since(page.friends.seq)) {
        page.friends.seq = line.seq;
        match line.source {
            Source::Out => {
                if let Some(event) = mcfriends::parse_event(&line.text) {
                    page.friends.events.push(event);
                    page.friends.quiet_until = Some(Instant::now() + QUIET);
                }
            }
            Source::Input if line.text.contains("whitelist") => page.friends.quiet_until = Some(Instant::now() + QUIET),
            _ => {}
        }
    }
    // Only a server we run, and only once it is up: it is the one that can
    // be told to read the list again.
    if p.state() != State::Running {
        return;
    }
    let now = Instant::now();
    if page.friends.quiet_until.is_some_and(|t| now < t) || page.friends.next.is_some_and(|t| now < t) {
        return;
    }
    page.friends.next = Some(now + EVERY);
    let changes = apply(page, folder);
    if !changes.added.is_empty() || !changes.removed.is_empty() {
        if let Some(p) = &page.process {
            reload(p, folder, &changes.removed);
        }
    }
}

/// "Remove from whitelist" on somebody we added. `false`: not one of ours,
/// so the server's own command should do it.
pub(super) fn remove(page: &mut McServerUi, folder: &Path, name: &str) -> bool {
    match mcfriends::keep_out(folder, name) {
        Ok(false) => false,
        Ok(true) => {
            page.players.reread();
            if let Some(p) = &page.process {
                reload(p, folder, &[name.to_owned()]);
            }
            true
        }
        Err(e) => {
            page.message = Some((e, true));
            true
        }
    }
}

/// The owner typed or pressed "whitelist add": the entry is theirs now.
pub(super) fn claimed(page: &mut McServerUi, folder: &Path, name: &str) {
    if let Err(e) = mcfriends::make_owners(folder, name) {
        page.message = Some((e, true));
    }
}

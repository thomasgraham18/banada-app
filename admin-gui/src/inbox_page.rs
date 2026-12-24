//! What the Inbox is made of: friends who pressed Request help (`help`), their
//! reports and the installs that failed (`desk`), the files they sent
//! (`files_card`), their logs (`logs_card`) and past help. It is read again
//! every few seconds on a background thread, so the dot in the navigation is
//! right on every page. `pages::friends::inbox` draws it.

use crate::pages::friends::FriendsTab;
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_admin::{
    desk::{self, Item, State, What},
    help_history, usage,
};
use banada_core::remote_help::HelpSession;

use crate::{
    app::{App, Screen},
    files_card::{self, FilesUi},
    help,
    logs_card::{self, LogsUi},
};

const EVERY: Duration = Duration::from_secs(15);
/// How many finished items the page lists.
pub const FINISHED_SHOWN: usize = 30;
/// How many past help sessions.
pub const PAST_SHOWN: usize = 50;

/// One past help session, and whose it was.
pub struct Past {
    pub id: String,
    pub who: String,
    pub signed: help::SignedIn,
    pub session: HelpSession,
}

fn past(dir: &std::path::Path) -> Vec<Past> {
    let labels = usage::load_labels(dir);
    let accounts = banada_admin::accounts::Accounts::read(dir).unwrap_or_default();
    let alike = banada_admin::accounts::same_names(dir, &accounts, &labels);
    let named = |(id, session): (String, HelpSession)| {
        let signed = help::signed_in_as(&accounts, &alike, &id);
        let who = format!("{}{}", labels.get(&id).cloned().unwrap_or_else(|| usage::unnamed(&id)), signed.discord);
        Past { id, who, signed, session }
    };
    help_history::all(dir).into_iter().map(named).collect()
}

/// What one background read of the folder brings.
type Read = (Vec<Item>, files_card::Found, Vec<Past>, logs_card::Found);

/// The views of the Inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Needs,
    Files,
    Finished,
    Logs,
}

#[derive(Default)]
pub struct InboxUi {
    /// `None`: not picked since the page was opened.
    pub tab: Option<Tab>,
    pub items: Vec<Item>,
    pub files: FilesUi,
    pub logs: LogsUi,
    pub past: Vec<Past>,
    /// Notes being written, by install id and session.
    pub drafts: BTreeMap<(String, String), String>,
    /// Read at least once.
    pub looked: bool,
    loading: Option<Receiver<Read>>,
    last: Option<Instant>,
}

impl InboxUi {
    pub fn open_items(&self) -> usize {
        self.items.iter().filter(|i| i.state == State::Open).count()
    }

    /// Someone needs help, or sent files the owner hasn't seen.
    #[allow(dead_code)] // the menu's mark, if it wants one
    pub fn needs_a_look(&self) -> bool {
        self.open_items() > 0 || self.files.unseen()
    }

    /// Read the list again at the next frame.
    pub fn look_again(&mut self) {
        self.last = None;
    }

    /// After a change: drop a read under way, which may be older than it.
    pub fn changed(&mut self) {
        self.loading = None;
        self.last = None;
    }
}

/// Every frame, on every page.
pub fn tick(app: &mut App) {
    files_card::tick(app);
    if app.screen != Screen::Friends || app.friends_tab != FriendsTab::Inbox {
        app.inbox.tab = None;
    }
    if app.inbox.tab != Some(Tab::Files) {
        app.inbox.files.left();
    }
    let inbox = &mut app.inbox;
    if let Some(rx) = &inbox.loading {
        match rx.try_recv() {
            Ok((items, files, past, logs)) => {
                inbox.logs.take(logs);
                inbox.past = past;
                inbox.items = items;
                inbox.files.take(files);
                inbox.looked = true;
                inbox.loading = None;
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => inbox.loading = None,
        }
    }
    let Some(ws) = &app.ws else { return };
    if let Some(wait) = inbox.last.and_then(|t| EVERY.checked_sub(t.elapsed())) {
        app.egui.request_repaint_after(wait);
        return;
    }
    let dir = usage::dir_for_site(&ws.site());
    let (tx, rx) = mpsc::channel();
    let ctx = app.egui.clone();
    thread::spawn(move || {
        let _ = tx.send(({
            let hidden = banada_admin::hidden::load(&dir);
            let mut items = desk::items(&dir, usage::now_secs());
            items.retain(|i| i.id.as_ref().is_none_or(|id| !hidden.contains(id)));
            items
        }, files_card::look(&dir), past(&dir), logs_card::look(&dir)));
        ctx.request_repaint();
    });
    inbox.loading = Some(rx);
    inbox.last = Some(Instant::now());
}

/// "Installing Our SMP 1.0.4 failed 3 times".
pub fn failed_line(item: &Item, name: &dyn Fn(&str) -> String) -> String {
    let What::Failed { pack, outcome, times } = &item.what else { return String::new() };
    if outcome.action == "help" {
        return match *times {
            1 => "Request help didn't get through".into(),
            n => format!("Request help didn't get through {n} times"),
        };
    }
    let verb = match outcome.action.as_str() {
        "update" => "Updating",
        "repair" => "Repairing",
        "remove" => "Removing",
        "download" => "Downloading",
        _ => "Installing",
    };
    let mut line = format!("{verb} {}", name(pack));
    if !outcome.pack_version.is_empty() {
        line.push_str(&format!(" {}", outcome.pack_version));
    }
    line.push_str(" failed");
    if *times > 1 {
        line.push_str(&format!(" {times} times"));
    }
    line
}

/// The whole item as text, to paste somewhere.
pub fn as_text(item: &Item, name: &dyn Fn(&str) -> String) -> String {
    let mut parts = vec![format!("{}, {}", item.who, usage::format_utc(item.t))];
    match &item.what {
        What::Report { note, .. } => parts.extend(note.clone()),
        What::Failed { outcome, .. } => {
            parts.push(failed_line(item, name));
            parts.extend(outcome.error.clone());
        }
    }
    parts.extend(item.pc.as_ref().map(|pc| pc.summary()));
    if let What::Report { text, .. } = &item.what {
        parts.push(format!("\n{text}"));
    }
    parts.join("\n")
}

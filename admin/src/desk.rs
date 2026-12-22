//! The help inbox: everything friends sent that may need the owner, in one
//! list. Reports ("Send to Thomas") and failed installs, read back from the
//! files `inbox` writes; live help requests come from `help` in memory.
//!
//! An item stays open until the owner marks it done (`inbox-done.json`), or,
//! for a failure, until the same thing works for that friend after all.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

use banada_core::pc::PcInfo;

use crate::{
    inbox::{self, Outcome},
    usage::{self, Event},
};

const DONE: &str = "inbox-done.json";
/// Failures older than this are history, not something to help with.
const FAILURES_FOR_SECS: u64 = 30 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Report {
        /// The friend's own words.
        note: Option<String>,
        /// The app's diagnostics.
        text: String,
    },
    Failed {
        pack: String,
        /// The latest failure.
        outcome: Outcome,
        /// How often it failed in a row.
        times: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    /// The owner marked it done.
    Done,
    /// It worked for the friend later (when).
    Sorted(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Names this item in `inbox-done.json`. A new failure gets a new key,
    /// so something marked done comes back if it happens again.
    pub key: String,
    /// When (the latest failure), seconds since 1970.
    pub t: u64,
    pub id: Option<String>,
    /// The friend's name, or "unnamed friend (1a2b3c4d)".
    pub who: String,
    pub app_version: Option<String>,
    pub pc: Option<PcInfo>,
    pub what: What,
    pub state: State,
}

/// Everything in the inbox, newest first. `dir` is the usage folder.
pub fn items(dir: &Path, now: u64) -> Vec<Item> {
    let labels = usage::load_labels(dir);
    let done = load_done(dir);
    let who = |id: Option<&str>| match id {
        Some(id) => labels.get(id).cloned().unwrap_or_else(|| usage::unnamed(id)),
        None => "someone who doesn't send an ID".to_owned(),
    };

    let mut all: Vec<Item> = inbox::reports(dir)
        .into_iter()
        .map(|r| Item {
            key: format!("report:{}:{}", r.id.as_deref().unwrap_or(""), r.t),
            t: r.t,
            who: who(r.id.as_deref()),
            id: r.id,
            app_version: r.version,
            pc: r.pc,
            what: What::Report { note: r.note, text: r.text },
            state: State::Open,
        })
        .collect();

    // Failures in a row of one friend, pack and kind of work are one item;
    // a success after them settles it.
    let mut failing: BTreeMap<(String, String, &'static str), Item> = BTreeMap::new();
    for e in outcomes(dir, now.saturating_sub(FAILURES_FOR_SECS)) {
        let (Some(id), Some(outcome)) = (e.id, e.outcome) else { continue };
        let slot = (id.clone(), e.what.clone(), family(&outcome.action));
        if outcome.ok {
            if let Some(mut item) = failing.remove(&slot) {
                item.state = State::Sorted(e.t);
                all.push(item);
            }
            continue;
        }
        let before = match failing.get(&slot).map(|i| &i.what) {
            Some(What::Failed { times, .. }) => *times,
            _ => 0,
        };
        let item = Item {
            key: format!("failed:{id}:{}:{}", e.what, e.t),
            t: e.t,
            who: who(Some(&id)),
            app_version: e.version,
            pc: outcome.pc.as_deref().cloned(),
            what: What::Failed { pack: e.what, outcome, times: before + 1 },
            id: Some(id),
            state: State::Open,
        };
        failing.insert(slot, item);
    }
    all.extend(failing.into_values());

    for item in &mut all {
        if item.state == State::Open && done.contains(&item.key) {
            item.state = State::Done;
        }
    }
    all.sort_by_key(|i| std::cmp::Reverse(i.t));
    all
}

/// Installing, updating and repairing are the same work to a friend: any of
/// them succeeding settles a failure of another.
fn family(action: &str) -> &'static str {
    match action {
        "remove" => "remove",
        "download" => "download",
        _ => "install",
    }
}

/// The outcome lines since `since`, oldest first. Unreadable ones are skipped.
fn outcomes(dir: &Path, since: u64) -> Vec<Event> {
    let files = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| {
        p.extension().is_some_and(|e| e == "jsonl")
            && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("outcomes-"))
    });
    let mut events: Vec<Event> = files
        .filter_map(|f| fs::read_to_string(f).ok())
        .flat_map(|text| text.lines().filter_map(|l| serde_json::from_str::<Event>(l).ok()).collect::<Vec<_>>())
        .filter(|e| e.t >= since)
        .collect();
    events.sort_by_key(|e| e.t);
    events
}

fn load_done(dir: &Path) -> BTreeSet<String> {
    fs::read(dir.join(DONE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Mark an item done, or open it again. Keys of items that no longer exist
/// are dropped on the way.
pub fn set_done(dir: &Path, key: &str, done: bool, now: u64) -> io::Result<()> {
    let known: BTreeSet<String> = items(dir, now).into_iter().map(|i| i.key).collect();
    let mut keys = load_done(dir);
    keys.retain(|k| known.contains(k));
    if done {
        keys.insert(key.to_owned());
    } else {
        keys.remove(key);
    }
    let tmp = dir.join(format!("{DONE}.tmp"));
    fs::write(&tmp, serde_json::to_vec_pretty(&keys).map_err(io::Error::other)?)?;
    fs::rename(&tmp, dir.join(DONE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inbox::{accept, Post},
        server::ClientInfo,
    };
    use std::path::PathBuf;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const T: u64 = 1_766_210_000;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(name: &str) -> Tmp {
        let dir = std::env::temp_dir().join(format!("banada-desk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    fn event(dir: &Path, id: &str, action: &str, pack: &str, ok: bool, t: u64) {
        let who = ClientInfo { id: id.into(), version: Some("0.11.0".into()), usage: true };
        let body = serde_json::json!({
            "action": action, "pack": pack, "version": "1.0.0", "ok": ok,
            "error": (!ok).then_some("Disk full"), "pc": { "windows": "Windows 11", "memory_mb": 16000 },
        });
        accept(dir, Post::Event, Some(&who), body.to_string().as_bytes(), t).unwrap();
    }

    #[test]
    fn failures_group_and_settle_themselves() {
        let t = tmp("group");
        let dir = &t.0;
        event(dir, A, "install", "smp", false, T);
        event(dir, A, "install", "smp", false, T + 10);
        event(dir, B, "install", "smp", false, T + 20);
        event(dir, A, "download", "maps", true, T + 30);
        let all = items(dir, T + 100);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].id.as_deref(), all[0].state), (Some(B), State::Open));
        assert_eq!(all[0].who, "unnamed friend (bbbbbbbb)");
        assert!(matches!(&all[1].what, What::Failed { times: 2, pack, outcome } if pack == "smp" && outcome.error.as_deref() == Some("Disk full")));
        assert_eq!(all[1].pc.as_ref().unwrap().memory_mb, 16000);

        // A repair that works settles A's failed install; B's stays.
        event(dir, A, "repair", "smp", true, T + 40);
        let all = items(dir, T + 100);
        assert_eq!(all.iter().map(|i| i.state).collect::<Vec<_>>(), [State::Open, State::Sorted(T + 40)]);
        // Old failures are history.
        assert!(items(dir, T + FAILURES_FOR_SECS + 1_000).is_empty());
    }

    #[test]
    fn a_request_for_help_that_fails_shows_until_one_gets_through() {
        let t = tmp("help");
        let dir = &t.0;
        // As the app sends it: no version.
        let post = |ok: bool, now: u64| {
            let who = ClientInfo { id: A.into(), version: None, usage: true };
            let body = serde_json::json!({
                "action": "help", "pack": "remote-help", "version": "", "ok": ok,
                "error": (!ok).then_some("The download kept stopping."),
            });
            accept(dir, Post::Event, Some(&who), body.to_string().as_bytes(), now).unwrap();
        };
        post(false, T);
        assert_eq!(items(dir, T)[0].state, State::Open);
        post(true, T + 60);
        assert_eq!(items(dir, T + 60)[0].state, State::Sorted(T + 60));
    }

    #[test]
    fn done_stays_done_until_it_happens_again() {
        let t = tmp("done");
        let dir = &t.0;
        event(dir, A, "update", "smp", false, T);
        let who = ClientInfo { id: B.into(), version: None, usage: false };
        accept(dir, Post::Report, Some(&who), br#"{"text":"diagnostics","note":"help"}"#, T + 5).unwrap();
        let all = items(dir, T + 10);
        assert!(matches!(&all[0].what, What::Report { note, .. } if note.as_deref() == Some("help")));
        for item in &all {
            set_done(dir, &item.key, true, T + 10).unwrap();
        }
        assert!(items(dir, T + 10).iter().all(|i| i.state == State::Done));
        set_done(dir, &all[0].key, false, T + 10).unwrap();
        assert_eq!(items(dir, T + 10)[0].state, State::Open);

        // It fails again: the item is back, and the old key is dropped.
        event(dir, A, "update", "smp", false, T + 20);
        let all = items(dir, T + 30);
        assert_eq!(all[0].state, State::Open);
        set_done(dir, &all[0].key, true, T + 30).unwrap();
        assert_eq!(load_done(dir).len(), 1);
    }
}

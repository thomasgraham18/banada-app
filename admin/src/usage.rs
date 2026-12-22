//! A private log of who uses Banada and what they fetch.
//!
//! The site server calls [`UsageLog::record`] for each request it answers.
//! Every line goes into `<workspace>\usage\usage-YYYY-MM.jsonl` (one file a
//! month), a folder next to `site\`, so it is never served. [`summarize`]
//! reads the files back into one row per friend.
//!
//! Who is who: the app sends only a random install id and its version (see
//! `banada_core::identity`). The owner gives each id a friend's name in
//! `usage\labels.json` (the admin tool's Usage page does this). A browser or
//! an app from before this feature sends no id and shows up as "someone
//! unknown".
//!
//! What counts: a pack list fetch is the app opening or checking; a manifest
//! fetch only says the app looked at that pack (it loads every manifest each
//! time it shows a list, so it is not counted as an install); blob lines only
//! add to the bytes downloaded. Signatures and the old `games.json`
//! stub are not logged.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::server::{OnRequest, RequestLog};

/// The folder for the usage log of the site at `site`: `usage` beside it.
pub fn dir_for_site(site: &Path) -> PathBuf {
    site.parent().unwrap_or(site).join("usage")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The pack list: the app opened or checked for news.
    Catalog,
    /// A pack's file list: the app looked at the pack (every list load does).
    Pack,
    /// A file of a pack (only adds to bytes).
    Blob,
    /// The app-update feed.
    UpdateCheck,
    /// An installer or portable zip.
    AppDownload,
    /// What the app reported after an install, update, removal or download
    /// (posted to `/event`, see `inbox`).
    Outcome,
    /// The pack list was refused: access control is on and this id isn't
    /// approved, or the owner blocked it (`block`). Logged so the owner sees
    /// who is waiting to be let in, and whether a blocked PC keeps trying.
    Refused,
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Seconds since 1970 (UTC).
    pub t: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub kind: Kind,
    /// The pack id, or the release file name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
    pub bytes: u64,
    /// For `Kind::Outcome`: what happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<crate::inbox::Outcome>,
    /// The visitor's address (Cloudflare's `CF-Connecting-IP`), from 0.8.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// Cloudflare's guess at their country ("CA").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

/// What a request was, or `None` if it isn't worth a line.
fn classify(path: &str) -> Option<(Kind, String)> {
    let path = path.split(['?', '#']).next()?;
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["", "catalog.json"] => Some((Kind::Catalog, String::new())),
        ["", "manifests", file] => {
            let id = file.strip_suffix(".json")?;
            Some((Kind::Pack, id.to_owned()))
        }
        ["", "blobs", ..] => Some((Kind::Blob, String::new())),
        ["", "app", "latest.json"] => Some((Kind::UpdateCheck, String::new())),
        ["", "app", file] if file.starts_with("banada-") => Some((Kind::AppDownload, (*file).to_owned())),
        _ => None,
    }
}

/// The event for a request, if it should be logged: a successful GET of
/// something in `classify`.
pub fn event_for(log: &RequestLog, now: u64) -> Option<Event> {
    if log.method != "GET" {
        return None;
    }
    let (kind, what) = match (log.status, classify(&log.path)?) {
        (200 | 206, found) => found,
        // Only the pack list's refusal: one line per app check, not per file.
        (403, (Kind::Catalog, _)) => (Kind::Refused, String::new()),
        _ => return None,
    };
    let client = log.client.as_ref();
    // The player asked not to be logged; a refusal is still noted (id,
    // version and address, like any line), or the owner could never find
    // their PC to approve it.
    if client.is_some_and(|c| !c.usage) && kind != Kind::Refused {
        return None;
    }
    Some(Event {
        t: now,
        id: client.map(|c| c.id.clone()),
        version: client.and_then(|c| c.version.clone()),
        kind,
        what,
        bytes: log.bytes,
        outcome: None,
        ip: log.origin.ip.clone(),
        country: log.origin.country.clone(),
    })
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A monthly usage file stops taking lines past this size (a busy month of
/// friends is a few MB).
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// Extra room past the cap for refusal lines only.
const REFUSED_EXTRA_BYTES: u64 = 10 * 1024 * 1024;

/// Appends events to the monthly files.
pub struct UsageLog {
    dir: PathBuf,
    /// One writer at a time, so lines never interleave.
    write: Mutex<()>,
    failed: AtomicBool,
}

impl UsageLog {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        UsageLog { dir: dir.into(), write: Mutex::new(()), failed: AtomicBool::new(false) }
    }

    /// True if a line couldn't be written (disk full, folder locked).
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    /// Log `request` if it counts. Never panics and never blocks for long:
    /// it is called on the thread that answered the request.
    pub fn record(&self, request: &RequestLog) {
        let Some(event) = event_for(request, now()) else { return };
        if self.append(&event).is_err() {
            self.failed.store(true, Ordering::Relaxed);
        }
    }

    pub fn append(&self, event: &Event) -> std::io::Result<()> {
        let mut line = serde_json::to_string(event).map_err(std::io::Error::other)?;
        line.push('\n');
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        fs::create_dir_all(&self.dir)?;
        let (year, month, _) = civil(event.t / 86_400);
        let file = self.dir.join(format!("usage-{year:04}-{month:02}.jsonl"));
        // A stranger hammering the site must not fill the disk: past the cap
        // the month's file just stops growing. Refusals get a little more
        // room, so a new friend waiting to be approved still shows up.
        let cap = if event.kind == Kind::Refused { MAX_FILE_BYTES + REFUSED_EXTRA_BYTES } else { MAX_FILE_BYTES };
        if fs::metadata(&file).is_ok_and(|m| m.len() > cap) {
            return Err(std::io::Error::other("this month's usage log is full"));
        }
        OpenOptions::new().create(true).append(true).open(file)?.write_all(line.as_bytes())
    }

    /// A request callback that logs, then passes the request on to `next`.
    pub fn wrap(self: &Arc<Self>, next: OnRequest) -> OnRequest {
        let log = self.clone();
        Arc::new(move |request: RequestLog| {
            log.record(&request);
            next(request);
        })
    }
}

// -------------------------------------------------------------- Summary ---

/// What one friend has done.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Friend {
    /// `None` for requests that sent no id.
    pub id: Option<String>,
    /// The name the owner gave this id (from `labels.json`).
    pub name: Option<String>,
    /// The latest app version.
    pub version: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Times the app asked for the pack list (opened or checked).
    pub checks: u64,
    /// Per pack id: when its file list was last fetched. Not a count: the app
    /// fetches every pack's list each time it opens or refreshes.
    pub packs: BTreeMap<String, u64>,
    /// App installers or zips downloaded, by file name.
    pub app_downloads: BTreeMap<String, u64>,
    pub bytes: u64,
    /// What the app reported doing, newest first (at most `MAX_OUTCOMES`):
    /// (when, pack id, what happened).
    pub outcomes: Vec<(u64, String, crate::inbox::Outcome)>,
    /// Every address this install came from, most recent first.
    pub places: Vec<Place>,
    /// Their visits, newest first (at most `MAX_VISITS`).
    pub visits: Vec<Visit>,
    /// When the site last refused them the pack list (not approved, or blocked).
    pub refused: Option<u64>,
    /// How many visits there ever were (`visits` keeps the newest).
    pub sittings: u64,
    /// The days (since 1970, UTC) they were seen on.
    pub days: std::collections::BTreeSet<u64>,
}

/// How many outcomes are kept per friend in the summary.
pub const MAX_OUTCOMES: usize = 12;

/// How many visits are kept per friend in the summary.
pub const MAX_VISITS: usize = 30;

/// Requests closer together than this belong to the same visit.
pub const VISIT_GAP_SECS: u64 = 30 * 60;

/// One address a friend used.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place {
    pub ip: String,
    pub country: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Logged requests from there.
    pub requests: u64,
}

/// A run of requests with no gap longer than [`VISIT_GAP_SECS`]: one
/// sitting with the app open (it checks every 15 minutes).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Visit {
    pub start: u64,
    pub end: u64,
    pub ip: Option<String>,
    pub country: Option<String>,
    pub version: Option<String>,
    /// Pack list loads in this visit (opening the app, checks).
    pub checks: u64,
    pub bytes: u64,
    /// What happened in it, oldest first: "installed smp 1.0.3", ...
    pub did: Vec<String>,
}

impl Friend {
    /// "Alex", or the start of the id, or "someone unknown".
    pub fn label(&self) -> String {
        match (&self.name, &self.id) {
            (Some(name), _) => name.clone(),
            (None, Some(id)) => unnamed(id),
            // Never the address: that stays behind "Addresses" on the Usage page.
            (None, None) => "someone unknown (browser or older app)".into(),
        }
    }
}

/// What an install without a name is called: "unnamed friend (1a2b3c4d)".
pub fn unnamed(id: &str) -> String {
    format!("unnamed friend ({})", id.get(..8).unwrap_or(id))
}

/// Clear the log: move every log file (`usage-*.jsonl`, `outcomes-*.jsonl`)
/// in `dir` into a new `cleared-<date>-<time>` folder inside it, as a backup
/// the Usage page no longer reads. Names (`labels.json`), approvals
/// (`approved.json`), blocks (`blocked.json`) and reports stay. Returns the backup folder and how many
/// files were moved. The server opens a log file only for each line it
/// writes, so a file it is writing right now is retried briefly.
pub fn clear(dir: &Path, now: u64) -> std::io::Result<(PathBuf, usize)> {
    let (y, m, d) = civil_date(now);
    let rem = now % 86_400;
    let backup = dir.join(format!("cleared-{y:04}-{m:02}-{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60));
    let files: Vec<PathBuf> = fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    if files.is_empty() {
        return Ok((backup, 0));
    }
    fs::create_dir_all(&backup)?;
    for file in &files {
        let to = backup.join(file.file_name().unwrap_or_default());
        let mut tries = 0;
        loop {
            match fs::rename(file, &to) {
                Ok(()) => break,
                Err(_) if tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => return Err(e),
            }
        }
    }
    Ok((backup, files.len()))
}

/// Read every log file in `dir`. Missing folder = nobody yet. Lines that
/// don't parse are skipped. Most recently seen first.
pub fn summarize(dir: &Path) -> Vec<Friend> {
    let labels = load_labels(dir);
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    let mut events = Vec::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        events.extend(text.lines().filter_map(|l| serde_json::from_str::<Event>(l).ok()));
    }
    events.sort_by_key(|e| e.t);
    let mut friends = summarize_events(&events);
    for f in &mut friends {
        f.name = f.id.as_ref().and_then(|id| labels.get(id)).cloned();
    }
    friends
}

const LABELS: &str = "labels.json";

/// Install id -> the friend's name, as the owner typed it. Missing or
/// unreadable file = no labels.
pub fn load_labels(dir: &Path) -> BTreeMap<String, String> {
    fs::read(dir.join(LABELS))
        .ok()
        .and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok())
        .map(|labels| labels.into_iter().map(|(id, name)| (id, banada_core::identity::plain_direction(&name))).collect())
        .unwrap_or_default()
}

/// Name `id` (an empty name removes the label). Written to a temp file and
/// renamed, so a crash can't leave half a file.
pub fn set_label(dir: &Path, id: &str, name: &str) -> std::io::Result<()> {
    if !banada_core::identity::is_valid_install_id(id) {
        return Err(std::io::Error::other("not an install id"));
    }
    let mut labels = load_labels(dir);
    match banada_core::identity::clean_name(name) {
        Some(name) => labels.insert(id.to_owned(), name),
        None => labels.remove(id),
    };
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{LABELS}.tmp"));
    fs::write(&tmp, serde_json::to_vec_pretty(&labels).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, dir.join(LABELS))
}

/// `events` must be oldest first, so "latest name" is the last one seen.
/// Apps that send an id are one friend each; requests without an id are
/// grouped by address ("someone unknown" from each IP).
pub fn summarize_events(events: &[Event]) -> Vec<Friend> {
    let mut by_key: BTreeMap<(Option<String>, Option<String>), Friend> = BTreeMap::new();
    for e in events {
        let key = match &e.id {
            Some(id) => (Some(id.clone()), None),
            None => (None, e.ip.clone()),
        };
        let f = by_key.entry(key).or_insert_with(|| Friend {
            id: e.id.clone(),
            first_seen: e.t,
            ..Friend::default()
        });
        f.last_seen = f.last_seen.max(e.t);
        f.first_seen = f.first_seen.min(e.t);
        if e.version.is_some() {
            f.version = e.version.clone();
        }
        f.bytes += e.bytes;
        f.days.insert(e.t / 86_400);
        match e.kind {
            Kind::Catalog => f.checks += 1,
            Kind::Pack => {
                let last = f.packs.entry(e.what.clone()).or_default();
                *last = (*last).max(e.t);
            }
            Kind::AppDownload => *f.app_downloads.entry(e.what.clone()).or_default() += 1,
            Kind::Outcome => {
                if let Some(o) = &e.outcome {
                    f.outcomes.push((e.t, e.what.clone(), o.clone()));
                }
            }
            Kind::Blob | Kind::UpdateCheck => {}
            Kind::Refused => f.refused = Some(f.refused.map_or(e.t, |t| t.max(e.t))),
        }
        if let Some(ip) = &e.ip {
            match f.places.iter_mut().find(|p| &p.ip == ip) {
                Some(p) => {
                    p.last_seen = p.last_seen.max(e.t);
                    p.requests += 1;
                    if e.country.is_some() {
                        p.country = e.country.clone();
                    }
                }
                None => f.places.push(Place { ip: ip.clone(), country: e.country.clone(), first_seen: e.t, last_seen: e.t, requests: 1 }),
            }
        }
        add_to_visits(&mut f.visits, e);
    }
    for f in by_key.values_mut() {
        f.sittings = f.visits.len() as u64;
        f.outcomes.reverse();
        f.outcomes.truncate(MAX_OUTCOMES);
        f.places.sort_by_key(|p| std::cmp::Reverse(p.last_seen));
        f.visits.reverse();
        f.visits.truncate(MAX_VISITS);
    }
    let mut friends: Vec<Friend> = by_key.into_values().collect();
    friends.sort_by_key(|f| std::cmp::Reverse(f.last_seen));
    friends
}

/// Add `e` to the last visit, or start a new one after a long gap (or a
/// change of address: another place is another sitting).
fn add_to_visits(visits: &mut Vec<Visit>, e: &Event) {
    let same = visits
        .last()
        .is_some_and(|v| e.t.saturating_sub(v.end) <= VISIT_GAP_SECS && (e.ip.is_none() || v.ip.is_none() || v.ip == e.ip));
    if !same {
        visits.push(Visit { start: e.t, end: e.t, ..Visit::default() });
    }
    let Some(v) = visits.last_mut() else { return };
    v.end = v.end.max(e.t);
    if e.ip.is_some() {
        v.ip = e.ip.clone();
        v.country = e.country.clone().or(v.country.take());
    }
    if e.version.is_some() {
        v.version = e.version.clone();
    }
    v.bytes += e.bytes;
    let did = match e.kind {
        Kind::Catalog => {
            v.checks += 1;
            None
        }
        Kind::AppDownload => Some(format!("downloaded {}", e.what)),
        Kind::Outcome => e.outcome.as_ref().map(|o| outcome_line(&e.what, o)),
        Kind::Refused => Some("was refused the pack list".to_owned()),
        Kind::Pack | Kind::Blob | Kind::UpdateCheck => None,
    };
    if let Some(did) = did {
        v.did.push(did);
    }
}

/// Seconds since 1970 to (year, month, day), UTC.
pub fn civil_date(secs: u64) -> (u64, u64, u64) {
    civil(secs / 86_400)
}

use mccp_core::time::civil;

// File-name stamps and UTC dates, shared with the Minecraft server tools.
pub use mccp_core::time::{file_stamp, file_stamp_now, format_utc};

/// How long ago `secs` was, from `now`: "just now", "5 min ago", "3 h ago",
/// "yesterday", "4 days ago", or the date after a month. Avoids time zones.
pub fn format_ago(secs: u64, now: u64) -> String {
    let d = now.saturating_sub(secs);
    match d {
        0..60 => "just now".into(),
        60..3_600 => format!("{} min ago", d / 60),
        3_600..86_400 => format!("{} h ago", d / 3_600),
        86_400..172_800 => "yesterday".into(),
        172_800..2_592_000 => format!("{} days ago", d / 86_400),
        _ => {
            let (y, m, day) = civil(secs / 86_400);
            format!("on {y:04}-{m:02}-{day:02}")
        }
    }
}

/// Seconds since 1970 now (for `format_ago`).
pub fn now_secs() -> u64 {
    now()
}

/// A plain-text report, for the command line.
pub fn report(friends: &[Friend]) -> String {
    if friends.is_empty() {
        return "No one has used Banada since logging started.\n".into();
    }
    let mut out = String::new();
    for f in friends {
        out.push_str(&format!(
            "{}\n  version {}, first seen {}, last seen {}\n  opened/checked {} time(s), downloaded {}\n",
            f.label(),
            f.version.as_deref().unwrap_or("unknown"),
            format_utc(f.first_seen),
            format_utc(f.last_seen),
            f.checks,
            human_bytes(f.bytes),
        ));
        for place in &f.places {
            let country = place.country.as_deref().map(|c| format!(" ({c})")).unwrap_or_default();
            out.push_str(&format!("  from {}{country}: last seen {}, {} request(s)\n", place.ip, format_utc(place.last_seen), place.requests));
        }
        for (pack, last) in &f.packs {
            out.push_str(&format!("  pack {pack}: last looked at {}\n", format_utc(*last)));
        }
        for (file, n) in &f.app_downloads {
            out.push_str(&format!("  app file {file}: {n}x\n"));
        }
        for (t, pack, o) in &f.outcomes {
            out.push_str(&format!("  {} {}\n", format_utc(*t), outcome_line(pack, o)));
        }
    }
    out
}

/// "install smp 1.0.3: done" or "update smp 1.0.4: failed (Disk full)".
pub fn outcome_line(pack: &str, o: &crate::inbox::Outcome) -> String {
    let what = if o.pack_version.is_empty() { format!("{} {pack}", o.action) } else { format!("{} {pack} {}", o.action, o.pack_version) };
    match (o.ok, &o.error) {
        (true, _) => format!("{what}: done"),
        (false, Some(e)) => format!("{what}: failed ({e})"),
        (false, None) => format!("{what}: failed"),
    }
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{ClientInfo, Origin};

    fn req(path: &str, status: u16, bytes: u64, who: Option<&str>) -> RequestLog {
        RequestLog {
            method: "GET".into(),
            path: path.into(),
            status,
            bytes,
            client: who.map(|id| ClientInfo {
                id: id.into(),
                version: Some("0.5.0".into()),
                usage: true,
            }),
            origin: Origin { ip: Some("203.0.113.7".into()), country: Some("CA".into()) },
        }
    }

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn dates_are_right() {
        assert_eq!(format_utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_utc(1_766_210_160), "2025-12-20 05:56 UTC");
        assert_eq!(civil(19_782), (2024, 2, 29));
    }

    #[test]
    fn ago_reads_like_a_person() {
        let now = 1_766_210_160;
        assert_eq!(format_ago(now - 5, now), "just now");
        assert_eq!(format_ago(now - 300, now), "5 min ago");
        assert_eq!(format_ago(now - 3 * 3600, now), "3 h ago");
        assert_eq!(format_ago(now - 90_000, now), "yesterday");
        assert_eq!(format_ago(now - 4 * 86_400, now), "4 days ago");
        assert_eq!(format_ago(0, now), "on 1970-01-01");
        // A clock that is behind never gives "in the future".
        assert_eq!(format_ago(now + 50, now), "just now");
    }

    #[test]
    fn refusals_are_logged_once_per_check_and_quiet_apps_only_then() {
        let who = Some(A);
        let e = event_for(&req("/catalog.json", 403, 60, who), 1).unwrap();
        assert_eq!((e.kind, e.id.as_deref()), (Kind::Refused, Some(A)));
        assert!(event_for(&req(&format!("/blobs/ab/{}", "ab".repeat(32)), 403, 60, who), 1).is_none());
        assert!(event_for(&req("/manifests/smp.json", 403, 60, who), 1).is_none());
        let mut quiet = req("/catalog.json", 200, 100, who);
        quiet.client.as_mut().unwrap().usage = false;
        assert!(event_for(&quiet, 1).is_none());
        quiet.status = 403;
        assert_eq!(event_for(&quiet, 1).unwrap().kind, Kind::Refused);
        let friends = summarize_events(&[e]);
        assert_eq!(friends[0].refused, Some(1));
    }

    #[test]
    fn clearing_moves_the_log_aside_and_keeps_names() {
        let dir = std::env::temp_dir().join(format!("banada-usage-clear-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let log = UsageLog::new(&dir);
        log.record(&req("/catalog.json", 200, 100, Some(A)));
        fs::write(dir.join("outcomes-2026-12.jsonl"), b"").unwrap();
        set_label(&dir, A, "Alex").unwrap();
        assert_eq!(summarize(&dir).len(), 1);
        let (backup, moved) = clear(&dir, 1_766_210_160).unwrap();
        assert_eq!(moved, 2);
        assert!(summarize(&dir).is_empty());
        assert_eq!(load_labels(&dir).get(A).map(String::as_str), Some("Alex"));
        assert_eq!(fs::read_dir(&backup).unwrap().count(), 2);
        // Logging carries on into a fresh file.
        log.record(&req("/catalog.json", 200, 100, Some(A)));
        assert_eq!(summarize(&dir)[0].name.as_deref(), Some("Alex"));
        assert_eq!(clear(&dir, 1_766_210_161).unwrap().1, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_useful_requests_are_logged() {
        let who = Some(A);
        assert!(event_for(&req("/catalog.json", 200, 10, who), 1).is_some());
        assert!(event_for(&req("/catalog.json.sig", 200, 10, who), 1).is_none());
        assert!(event_for(&req("/games.json", 200, 10, who), 1).is_none());
        assert!(event_for(&req("/catalog.json", 404, 10, who), 1).is_none());
        let mut head = req("/catalog.json", 200, 0, who);
        head.method = "HEAD".into();
        assert!(event_for(&head, 1).is_none());
        let e = event_for(&req("/manifests/minecraft-main.json?x=1", 200, 5, who), 7).unwrap();
        assert_eq!((e.kind, e.what.as_str(), e.t), (Kind::Pack, "minecraft-main", 7));
        assert_eq!(event_for(&req("/manifests/p.json.sig", 200, 5, who), 1), None);
    }

    #[test]
    fn writes_lines_and_summarizes_per_friend() {
        let dir = std::env::temp_dir().join(format!("banada-usage-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let log = UsageLog::new(&dir);
        let alex = Some(A);
        log.record(&req("/catalog.json", 200, 100, alex));
        log.record(&req("/manifests/mc.json", 200, 50, alex));
        log.record(&req("/blobs/ab/abcd", 200, 1000, alex));
        log.record(&req("/manifests/mc.json", 200, 50, Some(A)));
        log.record(&req("/app/banada-0.5.0-setup.exe", 206, 300, Some(B)));
        log.record(&req("/catalog.json", 200, 100, None));
        assert!(!log.failed());
        set_label(&dir, A, " Alex G ").unwrap();
        let friends = summarize(&dir);
        assert_eq!(friends.len(), 3);
        let alex = friends.iter().find(|f| f.id.as_deref() == Some(A)).unwrap();
        assert_eq!(alex.name.as_deref(), Some("Alex G"));
        assert!(alex.packs.contains_key("mc"));
        assert_eq!((alex.checks, alex.bytes), (1, 1200));
        let b = friends.iter().find(|f| f.id.as_deref() == Some(B)).unwrap();
        assert_eq!(b.app_downloads["banada-0.5.0-setup.exe"], 1);
        assert!(b.label().starts_with("unnamed friend (bbbbbbbb"));
        set_label(&dir, A, "").unwrap();
        assert!(load_labels(&dir).is_empty());
        assert!(set_label(&dir, "../x", "no").is_err());
        assert!(friends.iter().any(|f| f.id.is_none() && f.checks == 1));
        let alex = friends.iter().find(|f| f.id.as_deref() == Some(A)).unwrap();
        assert_eq!(alex.places[0].country.as_deref(), Some("CA"));
        assert!(report(&friends).contains("Alex G"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profiles_keep_addresses_and_visits() {
        let at = |t: u64, path: &str, ip: &str| {
            let mut r = req(path, 200, 10, Some(A));
            r.origin.ip = Some(ip.into());
            event_for(&r, t).unwrap()
        };
        let events = vec![
            at(1_000, "/catalog.json", "203.0.113.7"),
            at(1_100, "/app/banada-0.7.0-setup.exe", "203.0.113.7"),
            at(1_900, "/catalog.json", "203.0.113.7"),
            // Two hours later, from another address: a new visit.
            at(9_000, "/catalog.json", "198.51.100.2"),
        ];
        let line = serde_json::to_string(&events[0]).unwrap();
        assert!(line.contains(r#""ip":"203.0.113.7""#) && line.contains(r#""country":"CA""#));
        let friends = summarize_events(&events);
        assert_eq!(friends.len(), 1);
        let f = &friends[0];
        assert_eq!(f.places.len(), 2);
        assert_eq!((f.places[0].ip.as_str(), f.places[0].requests), ("198.51.100.2", 1));
        assert_eq!((f.places[1].ip.as_str(), f.places[1].requests), ("203.0.113.7", 3));
        assert_eq!(f.visits.len(), 2);
        assert_eq!(f.visits[1].checks, 2);
        assert_eq!(f.visits[1].did, vec!["downloaded banada-0.7.0-setup.exe".to_owned()]);
        assert_eq!(f.visits[0].ip.as_deref(), Some("198.51.100.2"));
        // Lines from before this change have no address and still read.
        let old: Event = serde_json::from_str(r#"{"t":1,"kind":"catalog","bytes":0}"#).unwrap();
        assert_eq!(old.ip, None);
    }

    #[test]
    fn a_missing_folder_means_nobody() {
        assert!(summarize(Path::new("definitely/not/here")).is_empty());
    }

    #[test]
    fn usage_folder_sits_beside_site() {
        assert_eq!(dir_for_site(Path::new("/w/site")), PathBuf::from("/w/usage"));
    }
}

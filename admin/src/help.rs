//! "Request help" on the owner's side: who is asking right now.
//!
//! A friend's app posts `/help` (see `banada_core::remote_help::HelpPost`):
//! once to ask, then "still here" until it ends. Each install has at most
//! one request, kept in `help\` inside the usage folder (never served):
//!
//! * `<install id>.json`: the request, with the session's one-time password.
//!   The owner's Connect blanks the password (`take`), and the file goes when
//!   the session ends, is dismissed or stops saying "still here". It is the
//!   only place the password is ever written on this side. When the owner
//!   ends it (`dismiss`) the file stays, marked, until the app has heard.
//! * `<install id>.seen`: touched by "still here". A file of its own, so the
//!   server never writes back a password the admin tool just blanked.
//!
//! When a session finishes (their goodbye, `dismiss`, a newer request, or
//! expiry) it goes into `help_history`, without the password.
//!
//! The site server and Banada Admin are usually two programs; these files are
//! how one tells the other, one at a time (`lock`).

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use banada_core::{
    identity::is_valid_install_id,
    pc::PcInfo,
    remote_help::{HelpPost, EXPIRES_AFTER_SECS},
};
use serde::{Deserialize, Serialize};

use crate::{help_history, inbox::Refused, server::ClientInfo, usage};

/// Longest `/help` body accepted.
pub const MAX_BYTES: usize = 4 * 1024;

fn folder(dir: &Path) -> PathBuf {
    dir.join("help")
}

/// One friend's request.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// The friend's install id.
    pub id: String,
    pub session: String,
    pub remote_id: String,
    /// `None` once the owner connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Seconds since 1970 (UTC).
    pub t: u64,
    /// What the friend's PC looks like (apps after 0.12.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pc: Option<PcInfo>,
    /// The owner dismissed or ended it: their app is told, then closes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) ended: bool,
    /// When the owner pressed Connect (the first time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) connected: Option<u64>,
}

impl Request {
    pub fn new(id: String, session: String, remote_id: String, password: Option<String>, t: u64) -> Request {
        Request { id, session, remote_id, password, t, pc: None, ended: false, connected: None }
    }
}

/// Without the password, so it can't end up in a log by accident.
impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "help request from {} at {}", self.id, self.t)
    }
}

fn request_file(dir: &Path, id: &str) -> PathBuf {
    folder(dir).join(format!("{id}.json"))
}

fn seen_file(dir: &Path, id: &str) -> PathBuf {
    folder(dir).join(format!("{id}.seen"))
}

/// Held while the files are read and changed, in either program, so neither
/// undoes what the other just wrote. The system lets go if a program dies.
pub(crate) fn lock(dir: &Path) -> std::io::Result<fs::File> {
    fs::create_dir_all(folder(dir))?;
    let file = fs::File::create(folder(dir).join("lock"))?;
    file.lock()?;
    Ok(file)
}

fn read(dir: &Path, id: &str) -> Option<Request> {
    let r: Request = serde_json::from_slice(&fs::read(request_file(dir, id)).ok()?).ok()?;
    (r.id == id).then_some(r)
}

fn write(dir: &Path, request: &Request) -> std::io::Result<()> {
    let path = request_file(dir, &request.id);
    // Written aside and renamed, so a reader never sees half of it.
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(request).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, &path)
}

fn remove(dir: &Path, id: &str) {
    if is_valid_install_id(id) {
        let _ = fs::remove_file(request_file(dir, id));
        let _ = fs::remove_file(seen_file(dir, id));
    }
}

fn touched(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// When this friend's app last wrote. The later of the two files: a new
/// request is written just before its `.seen`.
fn last_seen(dir: &Path, id: &str) -> Option<SystemTime> {
    touched(&request_file(dir, id)).max(touched(&seen_file(dir, id)))
}

/// `last_seen` in seconds since 1970, for the end of a session nobody ended.
fn last_heard(dir: &Path, request: &Request) -> u64 {
    last_seen(dir, &request.id).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(request.t, |d| d.as_secs())
}

/// The request is over: note it in the history, unless `dismiss` already
/// did. Needs the lock. The history is a convenience: trouble writing it
/// must not keep a password on disk.
fn finished(dir: &Path, request: &Request, ended: u64) {
    if !request.ended {
        let _ = help_history::record(dir, request, ended);
    }
}

/// Check and act on one post. `client` is who sent it; the server has
/// already checked that it is approved. A friend can only ever touch their
/// own request.
pub fn accept(dir: &Path, client: Option<&ClientInfo>, body: &[u8], now: u64) -> Result<(), Refused> {
    let id = &client.ok_or(Refused::NoId)?.id;
    let post: HelpPost = serde_json::from_slice(body).map_err(|_| Refused::Bad)?;
    if !post.is_valid() {
        return Err(Refused::Bad);
    }
    let _lock = lock(dir).map_err(|_| Refused::Full)?;
    let current = |session: &str| read(dir, id).filter(|r| r.session == session);
    match post {
        HelpPost::Ask { session, remote_id, password, pc } => {
            let mut request = Request::new(id.clone(), session, remote_id, Some(password), now);
            request.pc = pc.map(|pc| pc.cleaned());
            if let Some(old) = read(dir, id) {
                if old.session == request.session {
                    // The same ask, tried again.
                    request.connected = old.connected;
                } else {
                    // Its goodbye never came; that may have been days ago.
                    finished(dir, &old, last_heard(dir, &old).min(now));
                }
            }
            write(dir, &request).and_then(|()| fs::write(seen_file(dir, id), b"")).map_err(|_| Refused::Full)
        }
        HelpPost::Alive { session } => {
            if current(&session).ok_or(Refused::Unknown)?.ended {
                return Err(Refused::Gone);
            }
            fs::write(seen_file(dir, id), b"").map_err(|_| Refused::Full)
        }
        HelpPost::End { session } => {
            // An old session's goodbye must not remove a newer request.
            if let Some(request) = current(&session) {
                finished(dir, &request, now);
                remove(dir, id);
            }
            Ok(())
        }
    }
}

/// The owner is connecting: blank the stored password (it was read by
/// `waiting`), leaving the request so both sides know it is being handled.
pub fn take(dir: &Path, request: &Request) -> std::io::Result<()> {
    change(dir, request, |stored| {
        let connected = stored.connected.or_else(|| (!stored.ended).then(usage::now_secs));
        Request { password: None, connected, ..stored }
    })
}

/// The owner doesn't want this request, or is done with it: it is gone from
/// `waiting`, and the friend's app closes the session within seconds. A newer
/// request from the same friend stays.
pub fn dismiss(dir: &Path, request: &Request) -> std::io::Result<()> {
    change(dir, request, |stored| {
        finished(dir, &stored, usage::now_secs());
        Request { password: None, ended: true, ..stored }
    })
}

fn change(dir: &Path, request: &Request, how: impl FnOnce(Request) -> Request) -> std::io::Result<()> {
    let _lock = lock(dir)?;
    match read(dir, &request.id) {
        Some(stored) if stored.session == request.session => write(dir, &how(stored)),
        _ => Ok(()),
    }
}

/// Requests whose app is still there, oldest first. Expired ones are deleted.
pub fn waiting(dir: &Path) -> Vec<Request> {
    waiting_at(dir, SystemTime::now())
}

fn waiting_at(dir: &Path, now: SystemTime) -> Vec<Request> {
    let mut all = Vec::new();
    if !folder(dir).exists() {
        return all;
    }
    let Ok(_lock) = lock(dir) else { return all };
    for entry in fs::read_dir(folder(dir)).into_iter().flatten().flatten() {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).filter(|s| is_valid_install_id(s)) else { continue };
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let gone = last_seen(dir, id).is_none_or(|t| now.duration_since(t).is_ok_and(|d| d > Duration::from_secs(EXPIRES_AFTER_SECS)));
        if gone {
            // It ended when it was last heard from, not now that we noticed.
            if let Some(request) = read(dir, id) {
                finished(dir, &request, last_heard(dir, &request));
            }
            remove(dir, id);
        } else if let Some(request) = read(dir, id).filter(|r| !r.ended) {
            all.push(request);
        }
    }
    all.sort_by_key(|r| r.t);
    all
}

/// Who a request is from, as the owner named them on the Usage page.
pub fn name(labels: &std::collections::BTreeMap<String, String>, request: &Request) -> String {
    labels.get(&request.id).cloned().unwrap_or_else(|| format!("Unnamed friend ({})", request.id.get(..8).unwrap_or("?")))
}

/// `name`, reading the names from the usage folder.
pub fn names(dir: &Path) -> std::collections::BTreeMap<String, String> {
    usage::load_labels(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::remote_help::{new_password, new_session};

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn who(id: &str) -> ClientInfo {
        ClientInfo { id: id.into(), version: None, usage: true }
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-help-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn post(dir: &Path, id: &str, post: &HelpPost) -> Result<(), Refused> {
        accept(dir, Some(&who(id)), &serde_json::to_vec(post).unwrap(), 100)
    }

    fn ask(session: &str, password: &str) -> HelpPost {
        HelpPost::Ask { session: session.into(), remote_id: "123456789".into(), password: password.into(), pc: Some(Box::new(PcInfo { memory_mb: 16_000, ..PcInfo::default() })) }
    }

    /// Everything in the help folder and beside it (the history).
    fn everything_written(dir: &Path) -> String {
        let read = |d: PathBuf| fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().is_file());
        read(dir.to_owned()).chain(read(folder(dir))).map(|e| fs::read_to_string(e.path()).unwrap()).collect()
    }

    fn requests_written(dir: &Path) -> usize {
        fs::read_dir(folder(dir)).into_iter().flatten().flatten().filter(|e| e.path().file_name().is_some_and(|n| n != "lock")).count()
    }

    #[test]
    fn a_session_from_asking_to_ending() {
        let dir = tmp("session");
        let (s, pw) = (new_session(), new_password().unwrap());
        assert_eq!(post(&dir, A, &HelpPost::Alive { session: s.clone() }), Err(Refused::Unknown));
        post(&dir, A, &ask(&s, &pw)).unwrap();
        let all = waiting(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].password.as_deref(), Some(pw.as_str()));
        assert!(!format!("{all:?}").contains(&pw));
        assert_eq!(all[0].pc.as_ref().unwrap().memory_mb, 16_000);

        // Connecting blanks the password for good; "still here" can't bring it back.
        take(&dir, &all[0]).unwrap();
        post(&dir, A, &HelpPost::Alive { session: s.clone() }).unwrap();
        assert_eq!(waiting(&dir)[0].password, None);
        assert!(!everything_written(&dir).contains(&pw));

        post(&dir, A, &HelpPost::End { session: s }).unwrap();
        assert!(waiting(&dir).is_empty() && requests_written(&dir) == 0);
        let history = help_history::all(&dir);
        assert_eq!(history.len(), 1);
        assert!(history[0].1.connected.is_some());
        assert!(!everything_written(&dir).contains(&pw));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn friends_and_old_sessions_only_touch_their_own() {
        let dir = tmp("own");
        let (s, old, pw) = (new_session(), new_session(), new_password().unwrap());
        post(&dir, A, &ask(&s, &pw)).unwrap();
        post(&dir, B, &HelpPost::End { session: s.clone() }).unwrap();
        post(&dir, A, &HelpPost::End { session: old.clone() }).unwrap();
        assert_eq!(post(&dir, B, &HelpPost::Alive { session: s.clone() }), Err(Refused::Unknown));
        assert_eq!(post(&dir, A, &HelpPost::Alive { session: old }), Err(Refused::Unknown));
        let first = waiting(&dir).remove(0);
        // Dismissed by the owner: the friend's app hears it is over.
        dismiss(&dir, &first).unwrap();
        assert!(waiting(&dir).is_empty() && !everything_written(&dir).contains(&pw));
        assert_eq!(post(&dir, A, &HelpPost::Alive { session: s }), Err(Refused::Gone));
        // They asked again: a late dismiss or connect of the first leaves it be.
        post(&dir, A, &ask(&new_session(), &pw)).unwrap();
        dismiss(&dir, &first).unwrap();
        take(&dir, &first).unwrap();
        assert_eq!(waiting(&dir)[0].password.as_deref(), Some(pw.as_str()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_silent_request_expires_and_is_deleted() {
        let dir = tmp("expiry");
        post(&dir, A, &ask(&new_session(), &new_password().unwrap())).unwrap();
        let after = |secs| SystemTime::now() + Duration::from_secs(secs);
        assert_eq!(waiting_at(&dir, after(EXPIRES_AFTER_SECS - 5)).len(), 1);
        assert!(waiting_at(&dir, after(EXPIRES_AFTER_SECS + 5)).is_empty());
        assert_eq!(requests_written(&dir), 0, "the password is gone from the disk too");
        assert!(!everything_written(&dir).contains("123456789"));
        let history = help_history::all(&dir);
        assert_eq!((history.len(), history[0].1.connected), (1, None));
        assert!(history[0].1.ended < usage::now_secs() + 5, "when it was last heard from");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_way_of_ending_is_noted_once_and_never_the_password() {
        let dir = tmp("noted").join("usage");
        let (s1, s2, s3, pw) = (new_session(), new_session(), new_session(), new_password().unwrap());
        fs::create_dir_all(dir.parent().unwrap().join("mock")).unwrap();
        fs::write(dir.parent().unwrap().join("mock").join("site.json"), br#"{"owner":"Tom"}"#).unwrap();
        // Dismissed, then the app's goodbye: one entry.
        post(&dir, A, &ask(&s1, &pw)).unwrap();
        post(&dir, A, &ask(&s1, &pw)).unwrap();
        let first = waiting(&dir).remove(0);
        take(&dir, &first).unwrap();
        dismiss(&dir, &first).unwrap();
        dismiss(&dir, &first).unwrap();
        post(&dir, A, &HelpPost::End { session: s1.clone() }).unwrap();
        // Replaced by a newer request (the goodbye got lost), which then ends.
        post(&dir, A, &ask(&s2, &pw)).unwrap();
        post(&dir, A, &ask(&s3, &pw)).unwrap();
        post(&dir, A, &HelpPost::End { session: s3.clone() }).unwrap();
        let all = help_history::all(&dir);
        let mut ids: Vec<&str> = all.iter().map(|(_, s)| s.id.as_str()).collect();
        ids.sort_unstable();
        let mut want = [s1.as_str(), &s2, &s3];
        want.sort_unstable();
        assert_eq!(ids, want);
        assert!(all.iter().all(|(id, s)| id == A && s.helper == "Tom" && s.connected.is_some() == (s.id == s1)));
        let written = everything_written(&dir);
        assert!(written.contains(&s1) && !written.contains(&pw) && !written.contains("123456789"));
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn a_session_nobody_ended_is_not_as_long_as_the_wait_for_the_next() {
        let dir = tmp("forgotten");
        let (old, new, pw) = (new_session(), new_session(), new_password().unwrap());
        post(&dir, A, &ask(&old, &pw)).unwrap();
        take(&dir, &waiting(&dir).remove(0)).unwrap();
        // Their PC crashed and nobody looked; a day later they ask again.
        let day_later = usage::now_secs() + 24 * 60 * 60;
        let client = who(A);
        accept(&dir, Some(&client), &serde_json::to_vec(&ask(&new, &pw)).unwrap(), day_later).unwrap();
        let history = help_history::all(&dir);
        assert_eq!(history.len(), 1);
        assert!(history[0].1.id == old && history[0].1.seconds() < 60);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn odd_posts_are_refused() {
        let dir = tmp("odd");
        let good = serde_json::to_vec(&ask(&new_session(), &new_password().unwrap())).unwrap();
        assert_eq!(accept(&dir, None, &good, 1), Err(Refused::NoId));
        let bad_id = String::from_utf8(good).unwrap().replace("123456789", "1 --option x");
        for body in ["nope", r#"{"do":"run"}"#, r#"{"do":"alive","session":"../x"}"#, &bad_id] {
            assert_eq!(accept(&dir, Some(&who(A)), body.as_bytes(), 1), Err(Refused::Bad), "{body}");
        }
        assert!(!dir.exists());
    }
}

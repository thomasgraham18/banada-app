//! Help sessions that are over: `help-history.json` in the usage folder
//! (never served), by install id, oldest first. `help` adds one whenever a
//! request finishes; the owner writes notes on them in the Inbox; a friend
//! gets only their own (`POST /help/history`). An entry is a
//! `HelpSession`, which has no place for the password or the RustDesk id.
//!
//! Every write holds `help`'s lock, so the site server and Banada Admin can't
//! undo each other's change.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use banada_core::remote_help::{clean_note, HelpSession, HISTORY_SHOWN};
use serde::{Deserialize, Serialize};

use crate::{accounts::Accounts, help, site_settings::SiteSettings};

const FILE: &str = "help-history.json";
/// The most sessions kept per install; the oldest go first.
const KEEP: usize = 200;
/// Who helped, if the owner never gave a name.
const HELPER: &str = "Thomas";

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    session: HelpSession,
    /// The Discord account the PC belonged to then, so that a PC handed on
    /// to someone else doesn't show them what came before. Never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    account: Option<String>,
}

type History = BTreeMap<String, Vec<Entry>>;

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Only a missing file is an empty history: a damaged one is left alone.
fn read(dir: &Path) -> std::io::Result<History> {
    match fs::read(path(dir)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(std::io::Error::other),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(History::default()),
        Err(e) => Err(e),
    }
}

fn write(dir: &Path, all: &History) -> std::io::Result<()> {
    let tmp = path(dir).with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(all).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, path(dir))
}

/// The owner's first name, as the pack list gives it. `dir` is the usage
/// folder, beside `mock` in the workspace.
fn helper(dir: &Path) -> String {
    dir.parent()
        .and_then(|workspace| SiteSettings::load(&workspace.join("mock")).ok())
        .and_then(|settings| settings.cleaned().owner)
        .unwrap_or_else(|| HELPER.to_owned())
}

/// `request` finished at `ended`. The caller holds `help::lock`.
pub(crate) fn record(dir: &Path, request: &help::Request, ended: u64) -> std::io::Result<()> {
    let session = HelpSession {
        id: request.session.clone(),
        asked: request.t,
        connected: request.connected,
        ended: ended.max(request.t),
        helper: helper(dir),
        note: String::new(),
    };
    let Some(mut session) = session.cleaned() else { return Ok(()) };
    let account = Accounts::read(dir).ok().and_then(|a| a.of_device(&request.id).cloned());
    let mut all = read(dir)?;
    let list = all.entry(request.id.clone()).or_default();
    match list.iter_mut().find(|e| e.session.id == session.id) {
        Some(old) => {
            session.note = std::mem::take(&mut old.session.note);
            session.connected = session.connected.or(old.session.connected);
            old.session = session;
        }
        None => list.push(Entry { session, account }),
    }
    list.drain(..list.len().saturating_sub(KEEP));
    write(dir, &all)
}

/// Everyone's sessions with whose install id each was, newest first.
pub fn all(dir: &Path) -> Vec<(String, HelpSession)> {
    let mut list: Vec<(String, HelpSession)> = read(dir)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|(id, entries)| entries.into_iter().filter_map(move |e| Some((id.clone(), e.session.cleaned()?))))
        .collect();
    list.sort_by_key(|(_, s)| std::cmp::Reverse(s.ended));
    list
}

/// One friend's own sessions, newest first, at most `HISTORY_SHOWN`.
/// `installs` are the PCs they may see (the one asking, and with a signed-in
/// account all of its PCs). `account` is who they are, if anyone; `signed_in`
/// says they proved it, which also shows what they had on a PC since gone.
pub fn of_friend(dir: &Path, installs: &[String], account: Option<&str>, signed_in: bool) -> std::io::Result<Vec<HelpSession>> {
    let _lock = help::lock(dir)?;
    let mut list: Vec<HelpSession> = Vec::new();
    for (id, entries) in read(dir)? {
        let theirs_now = installs.contains(&id);
        for e in entries {
            let was_theirs = signed_in && e.account.is_some() && e.account.as_deref() == account;
            let here = theirs_now && (e.account.is_none() || e.account.as_deref() == account);
            if was_theirs || here {
                list.extend(e.session.cleaned());
            }
        }
    }
    list.sort_by_key(|s| std::cmp::Reverse(s.ended));
    list.truncate(HISTORY_SHOWN);
    Ok(list)
}

/// The owner's note on a session (empty: none).
pub fn set_note(dir: &Path, install_id: &str, session: &str, note: &str) -> std::io::Result<()> {
    let _lock = help::lock(dir)?;
    let mut all = read(dir)?;
    let entry = all.get_mut(install_id).and_then(|list| list.iter_mut().find(|e| e.session.id == session));
    let Some(entry) = entry else { return Err(std::io::Error::other("that session isn't in the list any more")) };
    entry.session.note = clean_note(note);
    write(dir, &all)
}

#[cfg(test)]
mod tests {
    fn holder() -> crate::accounts::Heard {
        let role = crate::accounts::ChosenRole { id: "900".into(), name: "the boys".into() };
        crate::accounts::Heard { member: true, role: Some(role), has_role: Some(true) }
    }

    use super::*;
    use banada_core::remote_help::new_session;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-history-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn done(dir: &Path, id: &str, asked: u64, ended: u64) -> String {
        let session = new_session();
        let request = help::Request::new(id.into(), session.clone(), "123456789".into(), Some("secret".into()), asked);
        record(dir, &request, ended).unwrap();
        session
    }

    #[test]
    fn a_friend_sees_only_their_own_and_the_note() {
        let dir = tmp("own");
        let mine = done(&dir, A, 100, 200);
        let theirs = done(&dir, B, 100, 300);
        set_note(&dir, A, &mine, " fixed the sound\n").unwrap();
        assert!(set_note(&dir, A, &theirs, "x").is_err());
        let seen = of_friend(&dir, &[A.into()], None, false).unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!((seen[0].id.as_str(), seen[0].note.as_str(), seen[0].helper.as_str()), (mine.as_str(), "fixed the sound", HELPER));
        assert_eq!(all(&dir).iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), [B, A], "newest first");
        assert!(!fs::read_to_string(path(&dir)).unwrap().contains("secret"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pc_handed_on_does_not_show_the_last_owners_sessions() {
        let dir = tmp("handed");
        let sign_in = |who: &str| {
            let profile = crate::accounts::Profile { id: who.into(), username: "u".into(), ..Default::default() };
            crate::accounts::sign_in(&dir, A, &profile, Some(&holder()), None, 10).unwrap();
        };
        sign_in("1000001");
        done(&dir, A, 100, 200);
        crate::accounts::sign_out_device(&dir, A).unwrap();
        sign_in("1000002");
        assert!(of_friend(&dir, &[A.into()], Some("1000002"), true).unwrap().is_empty());
        assert_eq!(of_friend(&dir, &[], Some("1000001"), true).unwrap().len(), 1);
        assert!(of_friend(&dir, &[], Some("1000001"), false).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_newest_are_kept_and_shown_and_a_damaged_file_is_left_alone() {
        let dir = tmp("cap");
        for n in 0..(KEEP as u64 + 5) {
            done(&dir, A, 100 + n, 200 + n);
        }
        assert_eq!(all(&dir).len(), KEEP);
        let seen = of_friend(&dir, &[A.into()], None, false).unwrap();
        assert_eq!((seen.len(), seen[0].ended), (HISTORY_SHOWN, 204 + KEEP as u64));
        fs::write(path(&dir), b"{ not json").unwrap();
        assert!(record(&dir, &help::Request::new(A.into(), new_session(), "123456".into(), None, 1), 2).is_err());
        assert_eq!(fs::read(path(&dir)).unwrap(), b"{ not json");
        let _ = fs::remove_dir_all(&dir);
    }
}

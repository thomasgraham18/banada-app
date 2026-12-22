//! Thomas first: which PCs are the owner's, and what only they get.
//!
//! Two things hang on the owner's PC list:
//!
//! * **A private release.** Built like any release but published into
//!   `<workspace>\private\app\`, outside the site. The server hands that
//!   feed and its files only to the owner's PCs; everyone else is served the
//!   public `site\app\` as before. `release::promote` later copies the very
//!   same signed files into the site.
//! * **Closed for work.** With the switch on, everyone else gets `503` for
//!   packs and for what friends share. A `503` reads as "the site is off":
//!   nobody is signed out or un-approved, and nothing is written.
//!
//! The owner's PCs are install ids (the same secret that approves a PC for
//! packs, sent only to this site), picked in Banada Admin or read from this
//! PC's own Banada. No account or name makes a PC the owner's.
//!
//! Stored as `owner.json` in the usage folder (never served). A file that is
//! missing or can't be read means no owner PCs and not closed: nothing
//! private is served, and a damaged file can't shut anyone out.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use banada_core::{identity::is_valid_install_id, update::parse_version};
use serde::{Deserialize, Serialize};

const FILE: &str = "owner.json";

/// The folder of a private release, beside the site folder. It is laid out
/// like a site (`app\latest.json`, ...), so `release` writes into it as is.
pub const PRIVATE_DIR: &str = "private";

/// What friends read when the owner hasn't written anything else.
pub const DEFAULT_MESSAGE: &str = "Banada is being worked on, back soon.";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    /// The owner's PCs (install ids).
    #[serde(default)]
    pub pcs: BTreeSet<String>,
    /// Closed for everyone else.
    #[serde(default)]
    pub closed: bool,
    /// What friends read while closed.
    #[serde(default)]
    pub message: String,
    /// The pack list's message from before closing, put back on opening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_before: Option<String>,
}

impl Owner {
    /// Only a missing file is empty; a damaged one is an error, so the admin
    /// tool never writes over a list it couldn't read.
    pub fn read(dir: &Path) -> Result<Owner, String> {
        match fs::read(dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice::<Owner>(&bytes)
                .map(|mut o| {
                    o.pcs.retain(|id| is_valid_install_id(id));
                    o
                })
                .map_err(|e| format!("{FILE} is damaged ({e})")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Owner::default()),
            Err(e) => Err(format!("{FILE} couldn't be read ({e})")),
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, dir.join(FILE))
    }

    pub fn is_owner(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.pcs.contains(id))
    }

    /// Is this request shut out by the switch? Never one of the owner's PCs,
    /// and never anyone while no PC of his is known: the switch must not be
    /// able to lock him out.
    pub fn shuts_out(&self, id: Option<&str>) -> bool {
        self.closed && !self.pcs.is_empty() && !self.is_owner(id)
    }

    pub fn closed_message(&self) -> &str {
        match self.message.trim() {
            "" => DEFAULT_MESSAGE,
            text => text,
        }
    }
}

/// The server's copy, read again whenever the file changes.
pub struct Cached {
    dir: PathBuf,
    state: Mutex<(Option<SystemTime>, Owner)>,
}

impl Cached {
    pub fn new(dir: impl Into<PathBuf>) -> Cached {
        Cached { dir: dir.into(), state: Mutex::default() }
    }

    pub fn get(&self) -> Owner {
        let stamp = fs::metadata(self.dir.join(FILE)).and_then(|m| m.modified()).ok();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if stamp.is_none() || state.0 != stamp {
            *state = match Owner::read(&self.dir) {
                Ok(owner) => (stamp, owner),
                // Locked for a moment, say: keep what was last read, and try again.
                Err(_) => (None, state.1.clone()),
            };
        }
        state.1.clone()
    }
}

/// The private release's folder for a site folder.
pub fn dir_for_site(site: &Path) -> PathBuf {
    site.parent().unwrap_or(site).join(PRIVATE_DIR)
}

/// The version released in `<dir>\app`, if any.
pub fn released_in(dir: &Path) -> Option<semver::Version> {
    let bytes = fs::read(dir.join("app").join("latest.json")).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    parse_version(value.get("version")?.as_str()?).ok()
}

/// The version only the owner has: a private release newer than the public one.
pub fn pending(site: &Path) -> Option<semver::Version> {
    let private = released_in(&dir_for_site(site))?;
    released_in(site).is_none_or(|public| private > public).then_some(private)
}

/// The install id of this PC's own installed Banada, if it has one.
pub fn this_pcs_id() -> Option<String> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("BanadaMods").join("settings.json");
    id_in(&fs::read(path).ok()?)
}

fn id_in(settings: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(settings).ok()?;
    let id = value.get("install_id")?.as_str()?;
    is_valid_install_id(id).then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const THEM: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-private-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn closing_never_shuts_out_the_owner() {
        let mut owner = Owner { closed: true, ..Owner::default() };
        assert!(!owner.shuts_out(Some(THEM)), "no PC of his known: nobody is shut out");
        owner.pcs.insert(ME.into());
        assert!(owner.shuts_out(Some(THEM)) && owner.shuts_out(None));
        assert!(!owner.shuts_out(Some(ME)));
        owner.closed = false;
        assert!(!owner.shuts_out(Some(THEM)));
    }

    #[test]
    fn a_damaged_file_serves_nothing_private_and_shuts_nobody_out() {
        let dir = tmp("damaged");
        fs::write(dir.join(FILE), b"{ no").unwrap();
        assert!(Owner::read(&dir).is_err());
        let owner = Cached::new(&dir).get();
        assert!(!owner.is_owner(Some(ME)) && !owner.shuts_out(Some(THEM)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_private_release_waits_until_the_public_one_reaches_it() {
        let ws = tmp("pending");
        let site = ws.join("site");
        let put = |dir: &Path, v: &str| {
            fs::create_dir_all(dir.join("app")).unwrap();
            fs::write(dir.join("app").join("latest.json"), format!("{{\"version\":\"{v}\"}}")).unwrap();
        };
        assert_eq!(pending(&site), None);
        put(&site, "0.32.0");
        put(&dir_for_site(&site), "0.33.0");
        assert_eq!(pending(&site).map(|v| v.to_string()).as_deref(), Some("0.33.0"));
        put(&site, "0.33.0");
        assert_eq!(pending(&site), None);
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn reads_the_id_from_banadas_settings() {
        assert_eq!(id_in(format!("{{\"install_id\":\"{ME}\"}}").as_bytes()).as_deref(), Some(ME));
        assert_eq!(id_in(b"{\"install_id\":\"short\"}"), None);
    }
}

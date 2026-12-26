//! Playtest mode's own things (`shell::playtest` is its window): whether
//! Banada is one, what it remembers, what it sends (`site`) and how its guest
//! played (`stats`).
//!
//! **Whose data folder.** A code reaches Banada as `--playtest CODE` or in
//! `playtest-code.txt` beside `banada.exe`; only `Code::parse` reads it. A PC
//! where Banada was never used plays in the normal folder, so that a later
//! sign-in keeps buddy and shells. A PC with a Banada in use ignores the file,
//! and `--playtest CODE` plays in a folder of its own beside the normal one.
//!
//! The mode is `playtest.json` in the data folder, until there is a
//! `signin.dat` beside it. The token is in `playtest.dat`, locked like
//! `signin.dat` (DPAPI) and never logged.

pub mod site;
pub mod stats;

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use banada_core::{
    appdirs::AppDirs,
    playtest::{Code, Stats},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ARG: &str = "--playtest";
/// What the installer writes beside the exe.
pub const CODE_FILE: &str = "playtest-code.txt";
const KEPT: &str = "playtest.json";
const TOKEN: &str = "playtest.dat";
/// A folder of its own is the normal one's name with this after it.
const SIDE: &str = "-playtest";

/// This run plays in a folder beside the normal one.
static ASIDE: AtomicBool = AtomicBool::new(false);

/// Is this run in a folder of its own beside the normal one? It is then not
/// the same Banada as the normal one (`background::claim_instance`).
#[cfg_attr(not(windows), allow(dead_code))] // only Windows knows of a second start
pub fn aside() -> bool {
    ASIDE.load(Ordering::Relaxed)
}

/// What is remembered of the playtest on this PC.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The link's code, once one came.
    pub code: String,
    /// The guest's name, once the site said yes.
    pub name: String,
    /// Their buddy and their 1,000 shells were given.
    pub begun: bool,
    /// What the site last said.
    pub closed: bool,
    pub removed: bool,
    /// When the site first said it doesn't know them (seconds since 1970; 0:
    /// it does). Only a second time a minute later ends it.
    pub gone_since: u64,
    /// Since when the site hasn't answered (seconds since 1970; 0: it does).
    pub unreachable_since: u64,
    pub stats: Stats,
    /// How often each bet was made, for the usual one.
    pub bets: BTreeMap<u64, u64>,
}

impl Kept {
    pub fn code(&self) -> Option<Code> {
        Code::parse(&self.code)
    }

    /// `None`: no playtest here. A damaged file is one that was begun afresh.
    pub fn read(data: &Path) -> Option<Kept> {
        let bytes = fs::read(data.join(KEPT)).ok()?;
        Some(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    pub fn write(&self, data: &Path) -> io::Result<()> {
        write_whole(data, KEPT, &serde_json::to_vec_pretty(self).map_err(io::Error::other)?)
    }
}

fn write_whole(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}.tmp"));
    let mut file = fs::File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    crate::services::account::patiently(|| fs::rename(&temp, dir.join(name)))
}

/// The guest's token, if this Windows user can open it.
pub fn token(data: &Path) -> Option<String> {
    let locked = fs::read(data.join(TOKEN)).ok()?;
    String::from_utf8(crate::services::account::unlock(&locked)?).ok().filter(|t| !t.is_empty())
}

/// Keep the token, or forget it (`None`). Where Windows can't lock it, it is
/// not written down at all: it then lasts until Banada closes, and the next
/// start joins again under the same name.
pub fn keep_token(data: &Path, token: Option<&str>) {
    match token {
        Some(token) => {
            if let Some(locked) = crate::services::account::lock(token.as_bytes()) {
                let _ = write_whole(data, TOKEN, &locked);
            }
        }
        None => {
            let _ = fs::remove_file(data.join(TOKEN));
        }
    }
}

/// The codes this start brought: from the command line, and from the file
/// beside the exe. Anything that is no code is ignored.
pub fn codes(args: impl IntoIterator<Item = OsString>, beside: Option<&Path>) -> (Option<Code>, Option<Code>) {
    let mut args = args.into_iter();
    let arg = args.find(|a| a == ARG).and_then(|_| args.next()).and_then(|a| a.to_str().and_then(Code::parse));
    let file = beside.and_then(|dir| {
        let path = dir.join(CODE_FILE);
        // One short line: a longer file is not ours.
        let small = fs::metadata(&path).ok().is_some_and(|m| m.len() <= 64);
        let text = small.then(|| fs::read_to_string(&path).ok()).flatten()?;
        Code::parse(text.trim_start_matches('\u{feff}').trim())
    });
    (arg, file)
}

fn signed_in(data: &Path) -> bool {
    data.join("signin.dat").exists()
}

/// Has Banada been used here: a buddy, a sign-in, a first launch begun, or
/// anything installed? Only looks; what can't be read counts as used.
fn used(data: &Path) -> bool {
    if signed_in(data) || data.join("igloo.json").exists() || fs::read_dir(banada_core::receipt::receipts_dir(data)).is_ok_and(|mut d| d.next().is_some()) {
        return true;
    }
    let settings = match fs::read(data.join("settings.json")) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes).ok(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return false,
        Err(_) => None,
    };
    let Some(settings) = settings else { return true };
    let said = |key: &str| settings.get(key).and_then(Value::as_bool) == Some(true);
    !settings.pointer("/buddy/name").and_then(Value::as_str).unwrap_or_default().is_empty()
        || settings.get("account").is_some_and(|a| !a.is_null())
        || ["wants_buddy", "just_useful", "door_later"].into_iter().any(said)
}

/// The playtest this run is, if it is one.
#[derive(Debug)]
pub struct Start {
    pub dirs: AppDirs,
    /// In a folder of its own, beside the normal one.
    pub aside: bool,
}

fn beside(data: &Path) -> PathBuf {
    let mut name = data.file_name().unwrap_or_default().to_os_string();
    name.push(SIDE);
    data.with_file_name(name)
}

/// Is this run a playtest, and in which folder? `None`: Banada as always. A
/// new code is written down where the playtest is.
pub fn decide(normal: &AppDirs, arg: Option<Code>, file: Option<Code>) -> Option<Start> {
    let data = normal.data();
    let in_mode = |data: &Path| !signed_in(data) && Kept::read(data).is_some();
    let (dirs, aside, code) = if in_mode(data) || (arg.is_some() || file.is_some()) && !used(data) {
        (normal.clone(), false, arg.or(file))
    } else {
        // In use: the file is nothing to it, and the normal folder stays as is.
        let code = arg?;
        (AppDirs::at(normal.mode(), beside(data)), true, Some(code))
    };
    let mut kept = Kept::read(dirs.data()).unwrap_or_default();
    if let Some(code) = code {
        kept.code = code.as_str().to_owned();
    }
    let _ = kept.write(dirs.data());
    Some(Start { dirs, aside })
}

/// For this run: work out whether it is a playtest, before anything else is
/// read or written.
pub fn start() -> Option<Start> {
    if crate::services::pretend::on() {
        return None;
    }
    let normal = crate::services::dirs::detected()?;
    let exe = std::env::current_exe().ok();
    let (arg, file) = codes(std::env::args_os().skip(1), exe.as_deref().and_then(Path::parent));
    let start = decide(&normal, arg, file)?;
    ASIDE.store(start.aside, Ordering::Relaxed);
    Some(start)
}

#[cfg(test)]
mod tests;

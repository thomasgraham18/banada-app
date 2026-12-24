//! What the ledgers that owe friends shells share (Hold'em's and the pot's):
//! the dues by friend. And what every store of the usage folder shares: a
//! file is written whole, set aside when damaged and left alone when it can't
//! be read.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::Path,
    thread,
    time::Duration,
};

use serde::{de::DeserializeOwned, Serialize};

/// Dues are kept this long, and this many a friend.
pub(crate) const OWED_SECS: u64 = 60 * 86_400;
pub(crate) const OWED_KEPT: usize = 200;

/// Another program (a backup, a virus scanner) may hold a file for a moment.
const TRIES: u32 = 3;
const TRY_EVERY: Duration = Duration::from_millis(50);

/// Shells owed for one seat.
pub(crate) trait Owed {
    fn ticket(&self) -> u64;
    /// Seconds since 1970.
    fn at(&self) -> u64;
}

impl Owed for banada_core::holdem::Due {
    fn ticket(&self) -> u64 {
        self.ticket
    }

    fn at(&self) -> u64 {
        self.at
    }
}

impl Owed for banada_core::pot::Due {
    fn ticket(&self) -> u64 {
        self.ticket
    }

    fn at(&self) -> u64 {
        self.at
    }
}

/// By the friend's key on this site.
pub(crate) type Dues<D> = BTreeMap<String, Vec<D>>;

pub(crate) fn push<D: Owed>(dues: &mut Dues<D>, key: &str, due: D) {
    let list = dues.entry(key.to_owned()).or_default();
    list.push(due);
    list.drain(..list.len().saturating_sub(OWED_KEPT));
}

/// Drop what is too old by `now` (seconds since 1970).
pub(crate) fn forget_old<D: Owed>(dues: &mut Dues<D>, now: u64) {
    dues.retain(|_, list| {
        list.retain(|d| now.saturating_sub(d.at()) < OWED_SECS);
        !list.is_empty()
    });
}

/// That due is in the friend's igloo. False if there was none.
pub(crate) fn got<D: Owed>(dues: &mut Dues<D>, key: &str, ticket: u64) -> bool {
    let Some(list) = dues.get_mut(key) else { return false };
    let had = list.len();
    list.retain(|d| d.ticket() != ticket);
    let gone = list.len() != had;
    if list.is_empty() {
        dues.remove(key);
    }
    gone
}

/// What `from` (a PC) was owed is `to`'s (its account). True if it was owed any.
pub(crate) fn rename<D: Owed>(dues: &mut Dues<D>, from: &str, to: &str) -> bool {
    let Some(mut list) = dues.remove(from) else { return false };
    let all = dues.entry(to.to_owned()).or_default();
    all.append(&mut list);
    all.sort_by_key(Owed::at);
    all.drain(..all.len().saturating_sub(OWED_KEPT));
    true
}

/// The bytes of `name` in `dir`; `None` only if there is no such file.
pub(crate) fn read(dir: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
    let mut tried = 1;
    loop {
        match fs::read(dir.join(name)) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if tried >= TRIES => return Err(e),
            Err(_) => thread::sleep(TRY_EVERY),
        }
        tried += 1;
    }
}

/// What `name` in `dir` holds; nothing yet if there is no file. A damaged one
/// is set aside under a name of its own. One that can't be read (locked by a
/// backup, say) is an error and stays where it is.
pub(crate) fn open<T: DeserializeOwned + Default>(dir: &Path, name: &str) -> io::Result<T> {
    let Some(bytes) = read(dir, name)? else { return Ok(T::default()) };
    if let Ok(kept) = serde_json::from_slice(&bytes) {
        return Ok(kept);
    }
    set_aside(dir, name)?;
    Ok(T::default())
}

pub(crate) fn save<T: Serialize>(dir: &Path, name: &str, kept: &T) -> io::Result<()> {
    write(dir, name, &serde_json::to_vec_pretty(kept).map_err(io::Error::other)?)
}

/// All of `bytes` or nothing, and on the disk when this returns.
pub(crate) fn write(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(name).with_extension("tmp");
    let mut out = File::create(&tmp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    fs::rename(&tmp, dir.join(name))
}

/// Keep a damaged file under a name of its own, by the time.
pub(crate) fn set_aside(dir: &Path, name: &str) -> io::Result<()> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let stem = name.trim_end_matches(".json");
    let aside = |n: u32| dir.join(format!("{stem}.damaged-{now}-{n}.json"));
    let free = (0..1000).map(aside).find(|p| !p.exists()).ok_or_else(|| io::Error::other("no name left"))?;
    fs::rename(dir.join(name), free)
}

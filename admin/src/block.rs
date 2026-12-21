//! Who the owner has blocked: install ids and internet addresses picked by
//! hand on the Usage page. Nothing is ever blocked automatically.
//!
//! The site server refuses everything a blocked PC or address asks for (packs,
//! the app's own files, reports, help) with `403`, whether or not access
//! control (`access`) is on, and even if the id is also approved.
//!
//! An id is one install; reinstalling Banada with its data deleted makes a new
//! one. An address is a whole internet connection, so everyone behind it is
//! refused. An IPv6 connection hands its PCs changing addresses that share
//! their first half, so that half (the /64) is what gets blocked.
//!
//! The address is Cloudflare's `CF-Connecting-IP`, which a visitor can't
//! forge through the tunnel (see `server::Origin`).
//!
//! Stored as `blocked.json` in the usage folder (beside `site\`, never
//! served), apart from `approved.json` so neither can damage the other.

use std::{
    collections::BTreeSet,
    fs,
    net::{IpAddr, Ipv6Addr},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use banada_core::identity::is_valid_install_id;
use serde::{Deserialize, Serialize};

const FILE: &str = "blocked.json";

/// One thing to block or unblock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// An install id.
    Id(String),
    /// An address as logged, or as `Blocked::ips` lists it.
    Ip(String),
}

/// The owner's block list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    /// Install ids (32 hex digits each).
    #[serde(default)]
    pub ids: BTreeSet<String>,
    /// IPv4 addresses, and IPv6 connections as `2001:db8:1:2::/64`.
    #[serde(default)]
    pub ips: BTreeSet<String>,
}

/// How an address is written in the list: IPv4 as it is, IPv6 as its /64.
/// `None` if it isn't an address.
pub fn address_key(text: &str) -> Option<String> {
    let ip: IpAddr = text.trim().trim_end_matches("/64").parse().ok()?;
    Some(match ip.to_canonical() {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => {
            let s = ip.segments();
            format!("{}/64", Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
    })
}

impl Blocked {
    /// Read `blocked.json` from the usage folder `dir`. Only a missing file
    /// means nobody is blocked; any other failure is an error, so the admin
    /// tool never writes over a list it couldn't read.
    pub fn read(dir: &Path) -> Result<Blocked, String> {
        match fs::read(dir.join(FILE)) {
            Ok(bytes) => {
                let read: Blocked = serde_json::from_slice(&bytes).map_err(|e| format!("blocked.json is damaged ({e})"))?;
                Ok(Blocked {
                    ids: read.ids.into_iter().filter(|id| is_valid_install_id(id)).collect(),
                    ips: read.ips.iter().filter_map(|ip| address_key(ip)).collect(),
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Blocked::default()),
            Err(e) => Err(format!("blocked.json couldn't be read ({e})")),
        }
    }

    /// Write it (temp file, then rename, so a crash can't leave half a file).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, dir.join(FILE))
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty() && self.ips.is_empty()
    }

    pub fn has(&self, who: &Who) -> bool {
        match who {
            Who::Id(id) => self.ids.contains(id),
            Who::Ip(ip) => !self.ips.is_empty() && address_key(ip).is_some_and(|key| self.ips.contains(&key)),
        }
    }

    /// Is a request with this id and address refused?
    pub fn refuses(&self, id: Option<&str>, ip: Option<&str>) -> bool {
        id.is_some_and(|id| self.ids.contains(id)) || ip.is_some_and(|ip| self.has(&Who::Ip(ip.to_owned())))
    }

    /// Block or unblock. Refuses anything that isn't an install id or address.
    pub fn set(&mut self, who: &Who, blocked: bool) -> std::io::Result<()> {
        let (list, key) = match who {
            Who::Id(id) if is_valid_install_id(id) => (&mut self.ids, id.clone()),
            Who::Id(_) => return Err(std::io::Error::other("not an install id")),
            Who::Ip(ip) => (&mut self.ips, address_key(ip).ok_or_else(|| std::io::Error::other("not an internet address"))?),
        };
        if blocked {
            list.insert(key);
        } else {
            list.remove(&key);
        }
        Ok(())
    }
}

/// The server's copy of `blocked.json`, read again whenever the file changes,
/// so a block applies from the next request without a restart.
pub struct Cached {
    path: PathBuf,
    dir: PathBuf,
    /// (the file's modified time when read, the last list that could be read).
    state: Mutex<(Option<SystemTime>, Option<Blocked>)>,
}

impl Cached {
    pub fn new(dir: impl Into<PathBuf>) -> Cached {
        let dir = dir.into();
        Cached { path: dir.join(FILE), dir, state: Mutex::new((None, None)) }
    }

    /// Is a request with this id and address refused? While the file can't be
    /// read, the last good list counts; without one (a file damaged before the
    /// server started) everyone is refused, like a damaged `approved.json`:
    /// a blocked PC must not get in because of a bad file.
    pub fn refuses(&self, id: Option<&str>, ip: Option<&str>) -> bool {
        // The time first: if the file changes while it is read, the next call
        // sees a newer time and reads it again.
        let stamp = fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        // No time: no file, or the last read failed. Always look again.
        if state.0 != stamp || state.0.is_none() {
            match Blocked::read(&self.dir) {
                Ok(list) => *state = (stamp, Some(list)),
                Err(_) => state.0 = None,
            }
        }
        state.1.as_ref().is_none_or(|list| list.refuses(id, ip))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-block-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn blocks_ids_and_addresses_and_lets_them_back() {
        let dir = tmp("rules");
        let mut list = Blocked::read(&dir).unwrap();
        assert!(list.is_empty() && !list.refuses(Some(A), Some("203.0.113.7")));
        list.set(&Who::Id(A.into()), true).unwrap();
        list.set(&Who::Ip("203.0.113.7".into()), true).unwrap();
        assert!(list.set(&Who::Id("nope".into()), true).is_err());
        assert!(list.set(&Who::Ip("nope".into()), true).is_err());
        list.save(&dir).unwrap();
        let mut list = Blocked::read(&dir).unwrap();
        assert!(list.refuses(Some(A), Some("198.51.100.2")), "the id, from anywhere");
        assert!(list.refuses(Some(B), Some("203.0.113.7")) && list.refuses(None, Some("203.0.113.7")));
        assert!(!list.refuses(Some(B), Some("203.0.113.70")) && !list.refuses(None, None));
        list.set(&Who::Id(A.into()), false).unwrap();
        list.set(&Who::Ip("203.0.113.7".into()), false).unwrap();
        assert!(list.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_ipv6_connection_is_blocked_as_a_whole() {
        let mut list = Blocked::default();
        list.set(&Who::Ip("2001:db8:1:2:aaaa::1".into()), true).unwrap();
        assert_eq!(list.ips.first().map(String::as_str), Some("2001:db8:1:2::/64"));
        assert!(list.refuses(None, Some("2001:db8:1:2:bbbb:cccc::9")));
        assert!(!list.refuses(None, Some("2001:db8:1:3::1")));
        // Unblocked by the text the list shows.
        list.set(&Who::Ip("2001:db8:1:2::/64".into()), false).unwrap();
        assert!(list.is_empty());
        // The same IPv4 address, written the IPv6 way.
        assert_eq!(address_key("::ffff:203.0.113.7").as_deref(), Some("203.0.113.7"));
    }

    #[test]
    fn the_server_copy_follows_the_file_and_survives_a_bad_one() {
        let dir = tmp("cached");
        let cached = Cached::new(&dir);
        assert!(!cached.refuses(Some(A), None));
        let mut list = Blocked::default();
        list.set(&Who::Id(A.into()), true).unwrap();
        list.save(&dir).unwrap();
        assert!(cached.refuses(Some(A), None));
        // Damaged while running: the last good list still counts.
        fs::write(dir.join(FILE), b"{ not json").unwrap();
        let file = fs::File::options().write(true).open(dir.join(FILE)).unwrap();
        file.set_modified(SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        assert!(cached.refuses(Some(A), None) && !cached.refuses(Some(B), None));
        assert!(Blocked::read(&dir).is_err(), "the admin tool must not write over it");
        // Damaged from the start: nobody gets in until it is fixed.
        assert!(Cached::new(&dir).refuses(Some(B), None));
        Blocked::default().save(&dir).unwrap();
        assert!(!cached.refuses(Some(A), None));
        let _ = fs::remove_dir_all(&dir);
    }
}

//! What finished games came to (`usage\holdem.json`, never served): what is
//! owed, the day's paid games, the month's wins and the Lucky Tusk.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use banada_core::holdem::{Due, GameEnd, Kind, Mark, Placed};
use serde::{Deserialize, Serialize};

use super::Pal;

/// Dues are kept this long, and this many a friend.
pub(super) const OWED_SECS: u64 = 60 * 86_400;
pub(super) const OWED_KEPT: usize = 200;
/// Chips games a friend is paid for in a day.
const PAID_A_DAY: u32 = 2;
/// For knocking a friend out, in a paid game.
const KNOCKOUT: u32 = 5;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Paid {
    /// The site's local day, which only goes forward.
    pub day: u64,
    /// Chips games ended that day, by friend.
    pub counts: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Ledger {
    /// By the friend's key on this site, like all of these.
    pub dues: BTreeMap<String, Vec<Due>>,
    pub paid: Paid,
    /// The month `wins` are of: year * 100 + month.
    pub month: u64,
    pub wins: BTreeMap<String, u32>,
    pub tusk: Option<String>,
}

/// One seat of a finished game.
#[derive(Clone)]
pub(super) struct Entrant {
    /// The friend's key on this site; `None` for a buddy.
    pub site: Option<String>,
    /// As apps know it.
    pub key: String,
    pub ticket: u64,
    /// Was dealt at least one hand.
    pub dealt: bool,
    /// Friends knocked out.
    pub knockouts: u8,
    pub marks: Vec<Mark>,
}

/// A finished game, the winner first.
#[derive(Clone)]
pub(super) struct Record {
    pub game: u64,
    pub kind: Kind,
    /// Seconds since 1970, and as the site's clock showed it.
    pub at: u64,
    pub local: u64,
    pub entrants: Vec<Entrant>,
}

impl Record {
    pub fn rename(&mut self, from: &str, to: &str, pal: Option<&Pal>) {
        if self.entrants.iter().any(|e| e.site.as_deref() == Some(to)) {
            return;
        }
        for entrant in self.entrants.iter_mut().filter(|e| e.site.as_deref() == Some(from)) {
            entrant.site = Some(to.to_owned());
            if let Some(pal) = pal {
                entrant.key.clone_from(&pal.key);
            }
        }
    }
}

/// The year and month (year * 100 + month) of a local time.
pub(super) fn month(local: u64) -> u64 {
    let (y, m, _) = mccp_core::time::civil(local / 86_400);
    y * 100 + m
}

/// A shell game's pot (`stake` from each of `n`) by place. Two or three: the
/// winner takes it. More: 35 % to the second, rounded down.
pub(super) fn shell_pays(stake: u32, n: usize) -> Vec<u32> {
    let pot = stake * n as u32;
    let second = if n >= 4 { pot * 35 / 100 } else { 0 };
    let mut pays = vec![0; n];
    if let Some(first) = pays.first_mut() {
        *first = pot - second;
    }
    if let Some(next) = pays.get_mut(1) {
        *next = second;
    }
    debug_assert_eq!(pays.iter().sum::<u32>(), pot);
    pays
}

/// The Walrus's prize for place `place` (from 0) with `real` friends playing.
pub(super) fn prize(real: usize, place: usize) -> u32 {
    let table: &[u32] = match real {
        0 | 1 => &[],
        2 => &[25, 10],
        _ => &[40, 20, 10],
    };
    table.get(place).copied().unwrap_or(0)
}

impl Ledger {
    /// Put a finished game in; how it ended, for everyone to see. Whoever was
    /// never dealt a hand is left out, so their app takes its buy-in back.
    pub fn apply(&mut self, record: &Record) -> GameEnd {
        let dealt: Vec<&Entrant> = record.entrants.iter().filter(|e| e.dealt).collect();
        let real = dealt.iter().filter(|e| e.site.is_some()).count();
        let of = dealt.len();
        let stake = match record.kind {
            Kind::Chips => 0,
            Kind::Shells(n) => n,
        };
        let pot = shell_pays(stake, of);
        let day = record.local / 86_400;
        if day > self.paid.day {
            self.paid = Paid { day, counts: BTreeMap::new() };
        }
        if month(record.local) > self.month {
            self.month = month(record.local);
            self.wins.clear();
        }
        let mut places = Vec::new();
        for (i, entrant) in dealt.iter().enumerate() {
            let place = i as u8 + 1;
            let mut pay = 0;
            if let Some(site) = &entrant.site {
                pay = match record.kind {
                    Kind::Shells(_) => pot.get(i).copied().unwrap_or(0),
                    Kind::Chips => {
                        let count = self.paid.counts.entry(site.clone()).or_default();
                        let paid = *count < PAID_A_DAY;
                        *count = count.saturating_add(1);
                        if paid { prize(real, i) + KNOCKOUT * u32::from(entrant.knockouts) } else { 0 }
                    }
                };
                let list = self.dues.entry(site.clone()).or_default();
                list.push(Due {
                    ticket: entrant.ticket,
                    game: record.game,
                    kind: record.kind,
                    stake,
                    pay,
                    place,
                    of: of as u8,
                    real: real as u8,
                    knockouts: entrant.knockouts,
                    marks: entrant.marks.clone(),
                    at: record.at,
                });
                list.drain(..list.len().saturating_sub(OWED_KEPT));
                if i == 0 && real >= 2 {
                    let wins = self.wins.entry(site.clone()).or_default();
                    *wins = wins.saturating_add(1);
                }
                if i == 0 && real >= 3 {
                    self.tusk = Some(site.clone());
                }
            }
            places.push(Placed { key: entrant.key.clone(), place, real: entrant.site.is_some(), pay });
        }
        self.dues.retain(|_, list| {
            list.retain(|d| record.at.saturating_sub(d.at) < OWED_SECS);
            !list.is_empty()
        });
        GameEnd { game: record.game, kind: Some(record.kind), places }
    }

    /// That due is in the friend's igloo. False if there was none.
    pub fn got(&mut self, key: &str, ticket: u64) -> bool {
        let Some(list) = self.dues.get_mut(key) else { return false };
        let had = list.len();
        list.retain(|d| d.ticket != ticket);
        let gone = list.len() != had;
        if list.is_empty() {
            self.dues.remove(key);
        }
        gone
    }

    /// What `from` (a PC) had is `to`'s (its account). True if it had anything.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let mut had = false;
        if let Some(mut list) = self.dues.remove(from) {
            let all = self.dues.entry(to.to_owned()).or_default();
            all.append(&mut list);
            all.sort_by_key(|d| d.at);
            all.drain(..all.len().saturating_sub(OWED_KEPT));
            had = true;
        }
        for counts in [&mut self.paid.counts, &mut self.wins] {
            if let Some(n) = counts.remove(from) {
                let all = counts.entry(to.to_owned()).or_default();
                *all = all.saturating_add(n);
                had = true;
            }
        }
        if self.tusk.as_deref() == Some(from) {
            self.tusk = Some(to.to_owned());
            had = true;
        }
        had
    }

    /// What was kept. A damaged file is set aside: its tickets are then
    /// unknown, so the buy-ins come back. One that can't be read (locked by a
    /// backup, say) is an error and stays where it is.
    pub fn open(dir: &Path) -> io::Result<Ledger> {
        let bytes = match fs::read(file(dir)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Ledger::default()),
            Err(e) => return Err(e),
        };
        if let Ok(ledger) = serde_json::from_slice(&bytes) {
            return Ok(ledger);
        }
        set_aside(dir)?;
        Ok(Ledger::default())
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = file(dir).with_extension("tmp");
        let mut out = File::create(&tmp)?;
        out.write_all(&serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        out.sync_all()?;
        drop(out);
        fs::rename(&tmp, file(dir))
    }
}

/// Keep a damaged file under a name of its own, by the time.
fn set_aside(dir: &Path) -> io::Result<()> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = |n: u32| dir.join(format!("holdem.damaged-{now}-{n}.json"));
    let free = (0..1000).map(name).find(|p| !p.exists()).ok_or_else(|| io::Error::other("no name left"))?;
    fs::rename(file(dir), free)
}

fn file(dir: &Path) -> PathBuf {
    dir.join("holdem.json")
}

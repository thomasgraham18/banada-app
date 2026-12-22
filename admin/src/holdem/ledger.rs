//! What finished games came to (`usage\holdem.json`, never served): what is
//! owed, the day's paid games, the month's wins and the Lucky Tusk.

use std::{collections::BTreeMap, io, path::Path};

use banada_core::holdem::{Due, GameEnd, Kind, Mark, Placed};
use serde::{Deserialize, Serialize};

use super::Pal;
use crate::dues::{self, Dues};

/// A shell game's pot by place: the same rule as the friends' pot.
pub(super) use banada_core::pot::shares as shell_pays;
#[cfg(test)]
pub(super) use crate::dues::OWED_KEPT;
pub(super) use crate::dues::OWED_SECS;

const FILE: &str = "holdem.json";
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
    pub dues: Dues<Due>,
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
                let due = Due {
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
                };
                dues::push(&mut self.dues, site, due);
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
        dues::forget_old(&mut self.dues, record.at);
        GameEnd { game: record.game, kind: Some(record.kind), places }
    }

    /// That due is in the friend's igloo. False if there was none.
    pub fn got(&mut self, key: &str, ticket: u64) -> bool {
        dues::got(&mut self.dues, key, ticket)
    }

    /// What `from` (a PC) had is `to`'s (its account). True if it had anything.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let mut had = dues::rename(&mut self.dues, from, to);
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
        dues::open(dir, FILE)
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        dues::save(dir, FILE, self)
    }
}

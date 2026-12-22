//! The pot friends play each other for, shared by the site and the app: every
//! friend pays the same buy-in to sit, and the game's result shares it out. No
//! shell is made or lost on the way. Igloo Hold'em's shell games share a pot by
//! the same rule (`shares`) but keep a ledger and a wire of their own.
//!
//! The owner's deliberate exception to "shells never move between friends".

use serde::{Deserialize, Deserializer, Serialize};

use crate::gamenight_result::NightGame;

/// What shells are counted in. Whole and exact: a split pot must come to what
/// was paid in.
pub type Shells = u32;

/// What a seat at a pot table may cost.
pub const BUY_INS: [Shells; 3] = [25, 50, 100];
/// The most who can pay into one pot.
pub const MOST_SEATS: usize = 6;

/// May a game be played for a pot?
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pot {
    /// Only ever for fun.
    #[default]
    Never,
    /// Whoever opens the table picks.
    May,
    /// There is no table of it for fun.
    Only,
}

/// The shells put down for a seat. `ticket`: the app's own random number for
/// this sit, never 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Buy {
    pub stake: Shells,
    pub ticket: u64,
}

impl Buy {
    pub fn allowed(self) -> bool {
        self.ticket != 0 && BUY_INS.contains(&self.stake)
    }
}

/// What a finished pot game came to for one seat, until the app says `got`.
/// Everyone who paid has one, also those who left (`pay` 0).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Due {
    pub ticket: u64,
    pub game: NightGame,
    pub room: u64,
    /// Shells paid to sit, and shells that come back.
    pub stake: Shells,
    pub pay: Shells,
    /// 1 won. Tied players have the same one.
    pub place: u8,
    /// How many paid.
    pub of: u8,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

impl Due {
    /// Could the rules have come to this, for a seat that cost `held`?
    pub fn possible(&self, held: Shells) -> bool {
        BUY_INS.contains(&self.stake)
            && self.stake == held
            && (2..=MOST_SEATS).contains(&usize::from(self.of))
            && self.pay <= held.saturating_mul(Shells::from(self.of))
    }
}

/// The asker's own part of the pots. Nobody else's is ever sent.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PotState {
    /// The seats that are paid for and not yet settled.
    pub tickets: Vec<u64>,
    #[serde(deserialize_with = "known")]
    pub owed: Vec<Due>,
}

fn known<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Due>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

/// A pot by place, `stake` from each of `paid`. Two or three: the winner takes
/// it. More: 35 % to the second, rounded down, and the rest to the first.
pub fn shares(stake: Shells, paid: usize) -> Vec<Shells> {
    let pot = stake * paid as Shells;
    let second = if paid >= 4 { pot * 35 / 100 } else { 0 };
    let mut shares = vec![0; paid];
    if let Some(first) = shares.first_mut() {
        *first = pot - second;
    }
    if let Some(next) = shares.get_mut(1) {
        *next = second;
    }
    shares
}

/// Share out the pot of a game in which `paid` friends put down `stake` each.
/// `places`: the seats still in at the end, the winner first, tied ones
/// together. Gives each its place and its shells. Tied seats pool the shares of
/// the places they fill and split them, odd shells going one each in seat
/// order; a share nobody is left to take is the first place's.
pub fn pays(stake: Shells, paid: usize, places: &[Vec<usize>]) -> Vec<(usize, u8, Shells)> {
    let shares = shares(stake, paid);
    let still_in: usize = places.iter().map(Vec::len).sum();
    let mut spare: Shells = shares.iter().skip(still_in).sum();
    let mut out = Vec::new();
    let mut at = 0;
    for group in places.iter().filter(|g| !g.is_empty()) {
        let mut seats = group.clone();
        seats.sort_unstable();
        let pool = shares.iter().skip(at).take(seats.len()).sum::<Shells>() + std::mem::take(&mut spare);
        let n = seats.len() as Shells;
        for (i, seat) in seats.iter().enumerate() {
            out.push((*seat, at as u8 + 1, pool / n + Shells::from((i as Shells) < pool % n)));
        }
        at += seats.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paid(stake: Shells, n: usize, places: &[&[usize]]) -> Vec<(usize, u8, Shells)> {
        pays(stake, n, &places.iter().map(|g| g.to_vec()).collect::<Vec<_>>())
    }

    #[test]
    fn the_winner_takes_a_small_pot_and_two_share_a_big_one() {
        assert_eq!(paid(50, 2, &[&[1], &[0]]), [(1, 1, 100), (0, 2, 0)]);
        assert_eq!(paid(25, 3, &[&[2], &[0], &[1]]), [(2, 1, 75), (0, 2, 0), (1, 3, 0)]);
        assert_eq!(paid(25, 5, &[&[0], &[1], &[2, 3, 4]]), [(0, 1, 82), (1, 2, 43), (2, 3, 0), (3, 3, 0), (4, 3, 0)]);
    }

    #[test]
    fn ties_pool_what_their_places_pay() {
        // Two at the top of three: 75 between them, the odd one to the first seat.
        assert_eq!(paid(25, 3, &[&[2, 0], &[1]]), [(0, 1, 38), (2, 1, 37), (1, 3, 0)]);
        // Two tied second of four share the second place's 35.
        assert_eq!(paid(25, 4, &[&[3], &[0, 1], &[2]]), [(3, 1, 65), (0, 2, 18), (1, 2, 17), (2, 4, 0)]);
        // A draw of all four: everyone's buy-in back.
        assert!(paid(25, 4, &[&[0, 1, 2, 3]]).iter().all(|p| p.2 == 25));
    }

    #[test]
    fn a_share_nobody_is_left_for_is_the_first_places() {
        assert_eq!(paid(100, 5, &[&[4]]), [(4, 1, 500)]);
        assert_eq!(paid(100, 4, &[&[], &[1, 2]]), [(1, 1, 200), (2, 1, 200)]);
    }

    #[test]
    fn no_shell_is_made_or_lost() {
        for stake in BUY_INS {
            for n in 2..=MOST_SEATS {
                assert_eq!(shares(stake, n).iter().sum::<Shells>(), stake * n as Shells);
                // Every way to leave some out and tie neighbours.
                for left in 1..=n {
                    for cuts in 0..1u32 << (left - 1) {
                        let mut places = vec![vec![0]];
                        for seat in 1..left {
                            if cuts >> (seat - 1) & 1 == 1 {
                                places.push(Vec::new());
                            }
                            places.last_mut().unwrap().push(seat);
                        }
                        let all = pays(stake, n, &places);
                        assert_eq!(all.iter().map(|p| p.2).sum::<Shells>(), stake * n as Shells, "{stake} {n} {places:?}");
                        assert_eq!(all.len(), left);
                    }
                }
            }
        }
    }

    #[test]
    fn a_due_the_rules_cannot_come_to_is_refused() {
        let due = Due { ticket: 7, game: NightGame::Dice, room: 1, stake: 50, pay: 150, place: 1, of: 3, at: 0 };
        assert!(due.possible(50));
        for bad in [Due { pay: 151, ..due.clone() }, Due { of: 7, ..due.clone() }, Due { of: 1, pay: 50, ..due.clone() }, Due { stake: 30, ..due.clone() }] {
            assert!(!bad.possible(bad.stake), "{bad:?}");
        }
        assert!(!due.possible(100));
    }

    #[test]
    fn a_due_this_version_cannot_read_leaves_the_rest() {
        let state: PotState = serde_json::from_str(r#"{"tickets":[4],"owed":[{"ticket":1,"game":"chutes","room":1,"stake":25,"pay":0,"place":1,"of":2},{"ticket":2,"game":"dice","room":1,"stake":25,"pay":50,"place":1,"of":2}]}"#).unwrap();
        assert_eq!((state.tickets, state.owed.len()), (vec![4], 1));
    }
}

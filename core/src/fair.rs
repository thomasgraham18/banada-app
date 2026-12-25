//! Proof that a round at Igloo 21's friends' table wasn't rigged, shared by
//! the site and the app.
//!
//! Before anyone bets, the site shows a `Seal`: a hash of the round's number
//! and a `Secret` it has just drawn. Each app sends a random salt with its
//! bet, and both shoes are shuffled from the secret and all the salts: the
//! site can't pick a shoe before it knows the salts, nor a friend at all. Once
//! the round is over the site publishes a `Proof`, and every app that bet
//! replays it (`check`).
//!
//! What it can't rule out: whoever runs the site could change its code to add
//! a salt of their own last, through a friend's seat that is really theirs.
//! That friend is then seen at the table, betting.
//!
//! The site deals and plays through `Spot`, which `replay` uses too: one
//! piece of code, so the two can't drift apart.

use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::{
    blackjack::{self as rules, Bank, Card, Round, SideKind, Stake, Table, MIN_BET},
    hands::{allowed, Play, Seat},
    table::{Answer, SEATS},
    update::{hex_bytes, to_hex},
};

/// The most picks a `Proof` may list.
pub const MAX_PLAYS: usize = 200;

/// What a round's shoes come from, until the round is over. It has no `Debug`
/// and no `Serialize`: the only way out is `open`.
pub struct Secret([u8; 32]);

impl Secret {
    pub fn new(bytes: [u8; 32]) -> Secret {
        Secret(bytes)
    }

    fn hasher(&self, label: &str, round: u64) -> Sha256 {
        let mut hash = Sha256::new();
        hash.update(label.as_bytes());
        hash.update(round.to_le_bytes());
        hash.update(self.0);
        hash
    }

    pub fn seal(&self, round: u64) -> Seal {
        Seal(self.hasher("banada-21-seal-v1", round).finalize().into())
    }

    /// The seeds of the seats' shoe and of the Walrus's. Friends' salts go in,
    /// seat 0 first; a buddy there for show has none.
    pub fn seeds(&self, round: u64, seated: &[Seated]) -> (u64, u64) {
        let mut salts: Vec<(u8, u64)> = seated.iter().filter_map(|s| Some((s.seat, s.salt?))).collect();
        salts.sort_unstable();
        let mut hash = self.hasher("banada-21-mix-v1", round);
        for (seat, salt) in salts {
            hash.update([seat]);
            hash.update(salt.to_le_bytes());
        }
        let mix: [u8; 32] = hash.finalize().into();
        let word = |at: usize| u64::from_le_bytes(std::array::from_fn(|i| mix[at + i]));
        (word(0), word(8))
    }

    /// The secret itself, to publish once its round is over.
    pub fn open(self) -> [u8; 32] {
        self.0
    }
}

/// The promise shown before the bets: 64 hex digits on the wire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seal([u8; 32]);

impl std::fmt::Display for Seal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&to_hex(&self.0))
    }
}

impl Serialize for Seal {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Seal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        hex_bytes(&String::deserialize(d)?).map(Seal).ok_or_else(|| D::Error::custom("not a seal"))
    }
}

/// A seat that was dealt in. No salt: a buddy there for show.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Seated {
    pub seat: u8,
    pub bet: u32,
    pub salt: Option<u64>,
    /// Had a Bust bet down: the Walrus draws out for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bust: bool,
}

/// One thing a seat did. Beat 0: the answer to the Walrus's ace.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Played {
    pub beat: u32,
    pub seat: u8,
    pub play: Play,
}

/// A finished round, opened.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Proof {
    pub round: u64,
    pub seal: Seal,
    /// 64 hex digits.
    pub secret: String,
    pub seats: Vec<Seated>,
    pub plays: Vec<Played>,
}

impl Proof {
    /// No bigger than a round can be, so one from a file or a site can be kept.
    pub fn fits(&self) -> bool {
        self.secret.len() == 64 && self.seats.len() <= SEATS && self.plays.len() <= MAX_PLAYS
    }
}

/// What an app keeps when it bets.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Promise {
    pub round: u64,
    pub seal: Seal,
    pub seat: u8,
    pub bet: u32,
    pub salt: u64,
}

/// Why a proof doesn't hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Broken {
    /// Another seal than promised, or the secret doesn't give it.
    Seal,
    /// My seat, bet or salt isn't in it. Another PC on my account may have bet
    /// first, so this accuses nobody.
    Bet,
    /// A friend's cards were gone before they could be compared (someone took
    /// the seat). Accuses nobody either.
    Unseen,
    /// Replaying it doesn't give the cards on the table.
    Cards,
}

impl Broken {
    /// Were the cards wrong, and not just impossible to check?
    pub fn accuses(self) -> bool {
        matches!(self, Broken::Seal | Broken::Cards)
    }
}

/// One seat's cards in a round, and what was put down and came back.
#[derive(Debug, Clone, Default)]
pub struct Spot {
    pub table: Table,
    /// This seat's own copy of the Walrus's shoe.
    pub walrus: Table,
    pub staked: u32,
    pub back: u32,
    pub bet: u32,
    pub fun: bool,
    /// Paid to the half chip, and the half chips put down and paid back.
    pub halves: bool,
    pub staked_halves: u32,
    pub back_halves: u32,
}

impl Spot {
    /// Deal a seat in from the seats' shoe, which moves on. `None` for a bet
    /// outside the table's limits.
    pub fn deal(bet: u32, shoe: &mut Table, walrus: &Table) -> Option<Spot> {
        Spot::deal_with(bet, [0; 3], SideKind::Bounty, shoe, walrus)
    }

    /// The same with side bets, on `SideKind::slots(third)`. They take no
    /// cards from the seats; a Bust bet makes the Walrus draw his hand out,
    /// so a proof records who had one (`Seated::bust`) and nothing else.
    pub fn deal_with(bet: u32, sides: [u32; 3], third: SideKind, shoe: &mut Table, walrus: &Table) -> Option<Spot> {
        Spot::deal_for(false, bet, sides, third, shoe, walrus)
    }

    /// The same, `halves`: for an app that can be paid half chips. The cards
    /// are the same either way, so a proof doesn't say which.
    pub fn deal_for(halves: bool, bet: u32, sides: [u32; 3], third: SideKind, shoe: &mut Table, walrus: &Table) -> Option<Spot> {
        let mut spot = Spot { walrus: walrus.clone(), bet, halves, ..Spot::default() };
        spot.table.take_shoe(shoe);
        // The shoe is shuffled already, so no seed is asked for.
        rules::deal_with(&mut spot, Stake::Shells(bet), sides, third, || 1).ok()?;
        shoe.take_shoe(&spot.table);
        Some(spot)
    }

    pub fn playing(&self) -> bool {
        self.table.playing()
    }

    /// Still to answer the Walrus's ace.
    pub fn asks(&self) -> bool {
        self.table.round.as_ref().is_some_and(|r| r.asks)
    }

    pub fn cards(&self) -> usize {
        self.table.round.as_ref().map_or(0, |r| r.hands.iter().map(|h| h.cards.len()).sum())
    }

    /// The total of the hand being played.
    pub fn total(&self) -> u32 {
        self.table.round.as_ref().and_then(|r| Some(r.hands[r.active()?].total())).unwrap_or(21)
    }

    /// What a buddy there for show does: no insurance, and hits below 17.
    pub fn buddy_play(&self) -> Play {
        match () {
            _ if self.asks() => Play::Decline,
            _ if self.total() < 17 => Play::Hit,
            _ => Play::Stand,
        }
    }

    /// May this pick be made? The app sees to the shells.
    pub fn may(&self, play: Play) -> bool {
        let seat = Seat { table: self.table.clone(), chips: u32::MAX, walrus: Table::default() };
        !matches!(play, Play::Deal(_)) && allowed(&seat, play)
    }

    /// Make a play, drawing from the seats' shoe.
    pub fn play(&mut self, shoe: &mut Table, play: Play) {
        self.table.take_shoe(shoe);
        match play {
            Play::Deal(_) => {}
            Play::Hit => rules::hit(self),
            Play::Stand => rules::stand(self),
            Play::Double => rules::double(self),
            Play::Split => rules::split(self),
            Play::Insure => rules::insure(self),
            Play::Decline => rules::decline(self),
            Play::EvenMoney => rules::even_money(self),
            Play::Surrender => rules::surrender(self),
        }
        shoe.take_shoe(&self.table);
    }
}

impl Bank for Spot {
    fn table(&self) -> &Table {
        &self.table
    }

    fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    fn affords(&self, _: Stake) -> bool {
        true
    }

    fn take(&mut self, stake: Stake) {
        if let Stake::Shells(n) = stake {
            self.staked = self.staked.saturating_add(n);
        }
    }

    fn give(&mut self, stake: Stake, times: u32) {
        if let Stake::Shells(n) = stake {
            self.back = self.back.saturating_add(n.saturating_mul(times));
        }
    }

    fn pays_halves(&self) -> bool {
        self.halves
    }

    fn give_halves(&mut self, n: u32) {
        self.back_halves = self.back_halves.saturating_add(n);
    }

    fn take_halves(&mut self, n: u32) {
        self.staked_halves = self.staked_halves.saturating_add(n);
    }

    fn dealer_card(&mut self) -> Card {
        self.walrus.draw()
    }
}

/// A round played again from its proof.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Replayed {
    /// Seat 0 first.
    pub seats: [Option<Round>; SEATS],
    /// All the Walrus drew for anyone.
    pub walrus: Vec<Card>,
}

/// Play a proof through the real rules. `None` if it isn't a whole round: a
/// list out of order, a play that isn't allowed (or not what a buddy there for
/// show does), or a friend's hand left unfinished. (A buddy's may be: a friend
/// who takes its seat in the middle of a round takes its cards off the table.)
pub fn replay(proof: &Proof) -> Option<Replayed> {
    if !proof.fits() {
        return None;
    }
    let secret = Secret::new(hex_bytes(&proof.secret)?);
    let mut seated = [None; SEATS];
    for s in &proof.seats {
        if seated.get_mut(usize::from(s.seat))?.replace(*s).is_some() {
            return None;
        }
    }
    let (seats_seed, walrus_seed) = secret.seeds(proof.round, &proof.seats);
    let (mut shoe, walrus) = (Table::shuffled(seats_seed), Table::shuffled(walrus_seed));
    let mut spots: [Option<Spot>; SEATS] = Default::default();
    for (spot, s) in spots.iter_mut().zip(&seated).rev() {
        if let Some(s) = s {
            // Any amount draws the same cards.
            let sides = if s.bust { [0, 0, MIN_BET] } else { [0; 3] };
            *spot = Some(Spot::deal_with(s.bet, sides, SideKind::Bust, &mut shoe, &walrus)?);
        }
    }
    // As the table plays: the ace is answered first (beat 0), then beat after
    // beat everyone still playing makes one play, seat 4 first.
    let mut plays = proof.plays.iter().peekable();
    let mut gone = [false; SEATS];
    let first = u32::from(!spots.iter().flatten().any(Spot::asks));
    for beat in first.. {
        let before = plays.len();
        for (seat, spot) in (0u8..SEATS as u8).zip(&mut spots).rev() {
            let i = usize::from(seat);
            let Some(spot) = spot.as_mut().filter(|s| !gone[i] && s.playing()) else { continue };
            let friend = seated[i].is_some_and(|s| s.salt.is_some());
            let Some(p) = plays.next_if(|p| (p.beat, p.seat) == (beat, seat)) else {
                if friend {
                    return None;
                }
                gone[i] = true;
                continue;
            };
            if !spot.may(p.play) || !friend && p.play != spot.buddy_play() {
                return None;
            }
            spot.play(&mut shoe, p.play);
        }
        if plays.len() == before {
            break;
        }
    }
    if plays.next().is_some() {
        return None;
    }
    let seats = spots.map(|spot| spot.and_then(|s| s.table.round));
    let walrus = seats.iter().flatten().map(|r| &r.dealer).max_by_key(|d| d.len()).cloned().unwrap_or_default();
    Some(Replayed { seats, walrus })
}

/// Everything about a proof that needs no table to compare with: the seal, my
/// bet, and that it replays.
pub fn verify(promise: &Promise, proof: &Proof) -> Result<Replayed, Broken> {
    let opened = hex_bytes(&proof.secret).map(Secret::new);
    if proof.round != promise.round || proof.seal != promise.seal || opened.is_none_or(|s| s.seal(promise.round) != promise.seal) {
        return Err(Broken::Seal);
    }
    let mine = (promise.seat, promise.bet, Some(promise.salt));
    if !proof.seats.iter().any(|s| (s.seat, s.bet, s.salt) == mine) {
        return Err(Broken::Bet);
    }
    replay(proof).ok_or(Broken::Cards)
}

/// Do the cards on `table` include the ones dealt to the one who promised?
/// If not (the seat was taken since, or the bet never got there) there is
/// nothing of theirs to check.
pub fn dealt_in(promise: &Promise, table: &Answer) -> bool {
    let seat = usize::from(promise.seat);
    table.seats.get(seat).is_some_and(|c| (c.you || table.me == Some(seat)) && !c.show && !c.hands.is_empty())
}

/// Does the proof of a finished round hold, for the one who promised, against
/// the cards `table` shows of it?
pub fn check(promise: &Promise, proof: &Proof, table: &Answer) -> Result<(), Broken> {
    let replayed = verify(promise, proof)?;
    // The longest hand the Walrus must be showing: its own for every friend,
    // and for every seat that still has its cards.
    let (mut need, mut unseen) = (0, false);
    for (i, round) in replayed.seats.iter().enumerate() {
        let shown = table.seats.get(i).map_or(&[][..], |c| &c.hands);
        if !shown.is_empty() && round.as_ref().is_none_or(|r| r.hands != shown) {
            return Err(Broken::Cards);
        }
        let friend = proof.seats.iter().any(|s| usize::from(s.seat) == i && s.salt.is_some());
        // A buddy for show has no say in the shuffle, and one whose cards are
        // still there has played them out.
        let show = table.seats.get(i).is_some_and(|c| c.show);
        let playing = round.as_ref().is_some_and(|r| !r.over());
        if !shown.is_empty() && (friend && show || playing) {
            return Err(Broken::Cards);
        }
        unseen |= friend && shown.is_empty();
        if let Some(round) = round.as_ref().filter(|_| friend || !shown.is_empty()) {
            need = need.max(round.dealer.len());
        }
    }
    // A seat that is shown must be one of the five.
    let extra = table.seats.iter().skip(SEATS).any(|c| !c.hands.is_empty());
    if extra || table.walrus.len() < need || !replayed.walrus.starts_with(&table.walrus) {
        return Err(Broken::Cards);
    }
    if unseen {
        return Err(Broken::Unseen);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

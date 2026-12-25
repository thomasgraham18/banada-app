//! The friends' table of Igloo 21 (`banada_core::table`): five seats, one
//! clock, Mr. Walrus. Only the site server has it.
//!
//! The table itself (`Game`) is in memory: a restart takes it away, and each
//! app gets back a bet on a round that never ended. Only what is owed for
//! finished rounds goes to disk (`usage\friends-table.json`, never served).
//!
//! `Game` has no clock of its own: it is told the time (`now`, milliseconds
//! since 1970) and does everything that is due by then. `Live` puts it behind
//! a lock, which is never held together with the lineup's, and lets questions
//! wait for a change.
//!
//! The rules are `banada_core::blackjack`'s own. Every seat plays against its
//! own copy of the Walrus's shoe, so all see the same cards; the seats' shoe
//! is one, handed from seat to seat, seat 4 first.
//!
//! Each round's shoes are sealed before the bets and opened afterwards
//! (`banada_core::fair`, which also deals and plays a seat). The secret stays
//! in memory until then, and is never logged or written down.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex, MutexGuard,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    shells::Shells,
    blackjack::{self as rules, Card, Table},
    fair::{Played, Proof, Seated, Secret, Spot},
    hands::{Play, Word},
    table::{
        Answer, Ask, Chair, Emote, Phase, Reaction, Settled, ASK_SECS, AWAY_SECS, BET_SECS, CARD_MS, HOLD_SECS, MAX_BET, MIN_BET,
        OWED_DAYS, OWED_KEPT, PICK_SECS, REACT_EVERY_MS, REACT_SHOW_MS, RESULT_MS, SEATS, SIT_OUT, WALRUS_MS,
    },
    update::to_hex,
};

use crate::dues;

/// How often a held question looks whether the server is stopping.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What is owed, by the friend's key on this site.
pub type Owed = BTreeMap<String, Vec<Settled>>;

/// Everyone who may sit: from their key on this site to the one apps know.
pub type Friends = BTreeMap<String, String>;

/// Who is in a seat.
#[derive(Debug, Clone, Default)]
struct Sitter {
    /// Their key on this site.
    key: String,
    /// There for show.
    show: bool,
    /// Has given the seat up; the cards stay until the next deal.
    gone: bool,
    /// Said `leave` (only sitting, betting or picking takes it back).
    left: bool,
    seen: u64,
    /// As last told.
    away: bool,
    misses: u8,
    /// On the coming round: how much, and for fun.
    bet: Option<(u32, bool)>,
    /// Chips on the side bets with it; none for fun.
    sides: [u32; 3],
    /// Shells a chip of it, to show the others.
    unit: Shells,
    /// Their app can be paid half chips on it.
    halves: bool,
    /// What their app sent with it, for the shuffle.
    salt: u64,
    pick: Option<Play>,
    /// What, its number, and when.
    reaction: Option<(Emote, u32, u64)>,
}

impl Sitter {
    fn absent(&self) -> bool {
        self.gone || self.left || self.away
    }

    fn quiet(&self, now: u64) -> bool {
        now.saturating_sub(self.seen) >= AWAY_SECS * 1000
    }
}

#[derive(Debug, Clone, Default)]
struct Place {
    who: Option<Sitter>,
    spot: Option<Spot>,
    /// Shells a chip on `spot`.
    unit: Shells,
}

pub struct Game {
    scored: Vec<(u64, String, i32)>,
    places: [Place; SEATS],
    friends: Friends,
    dice: fn() -> u64,
    /// Draws a round's secret; `None` if the system has no random numbers.
    draw: fn() -> Option<[u8; 32]>,
    /// This round's third side bet, settled by the first bet on it.
    third: Option<rules::SideKind>,
    /// This round's.
    secret: Option<Secret>,
    /// Who was dealt in, and what each did since.
    seated: Vec<Seated>,
    plays: Vec<Played>,
    /// The last finished round, opened.
    proof: Option<Proof>,
    rev: u64,
    phase: Phase,
    /// When the phase ends by itself.
    deadline: Option<u64>,
    round: u64,
    beat: u32,
    /// The seats' shoe.
    shoe: Table,
    walrus: Vec<Card>,
    over: bool,
    bonus: bool,
    /// Cards drawn that no clock has made time for yet.
    unseen: u64,
    /// The apps are still laying and showing the last round until then.
    laid: u64,
    reactions: u32,
    owed: Owed,
    /// `owed` has changed since it was written down.
    unsaved: bool,
}

impl Game {
    /// An empty table. `rev`: where the revisions start (not where they
    /// started last time).
    pub fn new(owed: Owed, rev: u64, dice: fn() -> u64, draw: fn() -> Option<[u8; 32]>) -> Game {
        Game {
            scored: Vec::new(),
            places: Default::default(),
            friends: Friends::new(),
            dice,
            draw,
            secret: draw().map(Secret::new),
            third: None,
            seated: Vec::new(),
            plays: Vec::new(),
            proof: None,
            rev,
            phase: Phase::Betting,
            deadline: None,
            round: dice().max(1),
            beat: 0,
            shoe: Table::default(),
            walrus: Vec::new(),
            over: false,
            bonus: false,
            unseen: 0,
            laid: 0,
            reactions: 0,
            owed,
            unsaved: false,
        }
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn set_friends(&mut self, friends: Friends) {
        self.friends = friends;
    }

    fn changed(&mut self) {
        self.rev += 1;
    }

    fn place_of(&self, key: &str) -> Option<usize> {
        self.places.iter().position(|p| p.who.as_ref().is_some_and(|w| w.key == key && !w.show))
    }

    /// Keys of the friends at the table.
    pub fn sitting(&self) -> BTreeSet<String> {
        self.places.iter().filter_map(|p| p.who.as_ref()).filter(|w| !w.show && !w.absent()).map(|w| w.key.clone()).collect()
    }

    /// Do everything that is due by `now`.
    pub fn tick(&mut self, now: u64) {
        loop {
            let at = self.deadline.map_or(now, |d| d.min(now));
            self.presence(at);
            let due = self.deadline.is_some_and(|d| d <= now);
            match self.phase {
                Phase::Betting => {
                    let friends = || self.places.iter().filter_map(|p| p.who.as_ref()).filter(|w| !w.show);
                    let bet = friends().any(|w| w.bet.is_some());
                    if !bet {
                        if self.deadline.take().is_some() {
                            self.changed();
                        }
                        break;
                    }
                    if !due && friends().any(|w| w.bet.is_none() && !w.absent()) {
                        break;
                    }
                    self.deal(at);
                }
                Phase::Asking | Phase::Picking => {
                    if !due && self.places.iter().any(Game::waited_for) {
                        break;
                    }
                    if self.phase == Phase::Asking {
                        self.answer_the_ace(at);
                    } else {
                        self.play_beat(at);
                    }
                }
                Phase::Unknown => break,
            }
        }
        self.presence(now);
        self.fill();
    }

    /// Is the clock running for the friend in this place?
    fn waited_for(place: &Place) -> bool {
        let here = place.who.as_ref().is_some_and(|w| !w.show && !w.absent() && w.pick.is_none());
        here && place.spot.as_ref().is_some_and(Spot::playing)
    }

    /// Who is away, who is no longer a friend, and whose seat is free.
    fn presence(&mut self, now: u64) {
        let betting = self.phase == Phase::Betting;
        let mut changed = false;
        for place in &mut self.places {
            let Some(who) = &mut place.who else { continue };
            let friend = self.friends.contains_key(&who.key);
            if who.show {
                if !friend {
                    *place = Place::default();
                    changed = true;
                }
                continue;
            }
            // No longer one of us: the round goes on by default.
            if !friend && !who.left {
                who.left = true;
                changed = true;
            }
            if !friend && betting && who.bet.take().is_some() {
                changed = true;
            }
            let away = who.quiet(now);
            if away != who.away {
                who.away = away;
                changed = true;
            }
            let in_it = if betting { who.bet.is_some() } else { place.spot.is_some() };
            if who.absent() && !in_it {
                if place.spot.is_none() {
                    place.who = None;
                    changed = true;
                } else if !who.gone {
                    who.gone = true;
                    changed = true;
                }
            }
        }
        if changed {
            self.changed();
        }
    }

    /// Between rounds, friends' buddies take the empty seats for show.
    fn fill(&mut self) {
        if self.phase != Phase::Betting {
            return;
        }
        for i in 0..SEATS {
            if self.places[i].who.is_some() {
                continue;
            }
            let seated = |key: &str| self.places.iter().any(|p| p.who.as_ref().is_some_and(|w| w.key == key));
            let free: Vec<&String> = self.friends.keys().filter(|k| !seated(k)).collect();
            if free.is_empty() {
                break;
            }
            let key = free[((self.dice)() % free.len() as u64) as usize].clone();
            self.places[i] = Place { who: Some(Sitter { key, show: true, ..Sitter::default() }), spot: None, unit: Shells::ZERO };
            self.changed();
        }
    }

    fn deal(&mut self, at: u64) {
        for place in &mut self.places {
            place.spot = None;
            place.unit = place.who.as_ref().filter(|w| w.bet.is_some()).map_or(Shells::ZERO, |w| w.unit);
            let Some(who) = &mut place.who else { continue };
            if !who.show && who.bet.is_none() {
                who.misses += 1;
            }
            if who.gone || who.misses >= SIT_OUT {
                place.who = None;
            }
        }
        self.fill();
        // Who is dealt in, with what on it, seat 0 first.
        let third = self.third(at);
        self.third = Some(third);
        let mut seated = Vec::new();
        for (seat, place) in (0u8..).zip(&mut self.places) {
            let Some(who) = &mut place.who else { continue };
            who.pick = None;
            // A buddy there for show plays too, with nothing on it.
            let bet = if who.show { Some((MIN_BET, true)) } else { who.bet.take() };
            let Some((bet, fun)) = bet else { continue };
            who.misses = 0;
            let sides = std::mem::take(&mut who.sides);
            let bust = third == rules::SideKind::Bust && sides[2] > 0;
            let halves = !fun && !who.show && who.halves;
            seated.push((Seated { seat, bet, salt: (!who.show).then_some(who.salt), bust }, fun, sides, halves));
        }
        self.seated = seated.iter().map(|s| s.0).collect();
        self.plays.clear();
        let (seats_seed, walrus_seed) = match &self.secret {
            Some(secret) => secret.seeds(self.round, &self.seated),
            None => ((self.dice)(), (self.dice)()),
        };
        self.shoe = Table::shuffled(seats_seed);
        let walrus = Table::shuffled(walrus_seed);
        let mut cards = 2;
        // Seat 4 first; the bets are within the limits.
        for &(Seated { seat, bet, .. }, fun, sides, halves) in seated.iter().rev() {
            if let Some(spot) = Spot::deal_for(halves, bet, sides, third, &mut self.shoe, &walrus) {
                cards += 2;
                self.places[usize::from(seat)].spot = Some(Spot { fun, ..spot });
            }
        }
        let up = self.places.iter().find_map(|p| p.spot.as_ref()?.table.round.as_ref()?.dealer.first().copied());
        self.walrus = up.into_iter().collect();
        (self.over, self.bonus, self.beat, self.unseen) = (false, false, 0, cards);
        if self.places.iter().any(|p| p.spot.as_ref().and_then(|s| s.table.round.as_ref()).is_some_and(|r| r.asks)) {
            self.phase = Phase::Asking;
            self.deadline = Some(at + ASK_SECS * 1000 + self.unseen * CARD_MS);
            self.unseen = 0;
            self.changed();
        } else {
            self.next_beat(at);
        }
    }

    /// Everyone's answer at once, so nothing shows before all are in.
    fn answer_the_ace(&mut self, at: u64) {
        for (seat, place) in (0u8..SEATS as u8).zip(&mut self.places).rev() {
            let (Some(who), Some(spot)) = (&mut place.who, &mut place.spot) else { continue };
            let play = who.pick.take().unwrap_or(Play::Decline);
            if spot.may(play) {
                self.plays.push(Played { beat: 0, seat, play });
                spot.play(&mut self.shoe, play);
            }
        }
        self.next_beat(at);
    }

    /// Apply the picks, right to left, with the default for those without one.
    fn play_beat(&mut self, at: u64) {
        for (seat, place) in (0u8..SEATS as u8).zip(&mut self.places).rev() {
            let (Some(who), Some(spot)) = (&mut place.who, &mut place.spot) else { continue };
            if !spot.playing() {
                continue;
            }
            let play = match who.pick.take() {
                _ if who.show => spot.buddy_play(),
                Some(pick) => pick,
                None if spot.total() < 12 => Play::Hit,
                None => Play::Stand,
            };
            let had = spot.cards();
            self.plays.push(Played { beat: self.beat, seat, play });
            spot.play(&mut self.shoe, play);
            self.unseen += (spot.cards() - had) as u64;
        }
        self.next_beat(at);
    }

    fn next_beat(&mut self, at: u64) {
        if !self.places.iter().any(|p| p.spot.as_ref().is_some_and(Spot::playing)) {
            self.end(at);
            return;
        }
        self.phase = Phase::Picking;
        self.beat += 1;
        self.deadline = Some(at + PICK_SECS * 1000 + self.unseen * CARD_MS);
        // Cards of a beat nobody is asked about are laid before the next.
        if self.places.iter().any(Game::waited_for) {
            self.unseen = 0;
        }
        self.changed();
    }

    /// Rounds scored since last asked: the round, whose, and what it brought
    /// in half bets (a win is +2), so that a full purse counts for nothing.
    pub fn take_scored(&mut self) -> Vec<(u64, String, i32)> {
        std::mem::take(&mut self.scored)
    }

    fn end(&mut self, at: u64) {
        // The Walrus drew only for those it mattered to: all the same cards.
        let longest = self.places.iter().filter_map(|p| Some(&p.spot.as_ref()?.table.round.as_ref()?.dealer)).max_by_key(|d| d.len());
        self.walrus = longest.cloned().unwrap_or_default();
        let bets: Vec<(String, &Spot)> = self
            .places
            .iter()
            .filter_map(|p| Some((p.who.as_ref().filter(|w| !w.show)?.key.clone(), p.spot.as_ref()?)))
            .collect();
        let ahead = |s: &Spot| s.table.round.as_ref().is_some_and(|r| { let g = r.hand_gain(); 2 * g.shells + g.halves > 0 });
        let bonus = bets.len() >= 2 && bets.iter().all(|(_, s)| ahead(s));
        let at_secs = at / 1000;
        let round = self.round;
        self.scored.extend(bets.iter().filter_map(|(key, s)| {
            // The hand only: a side bet says nothing of how it was played.
            let gain = s.table.round.as_ref()?.hand_gain();
            Some((round, key.clone(), i32::try_from((gain.shells * 2 + gain.halves) / i64::from(s.bet.max(1))).ok()?))
        }));
        // Nobody may be listening.
        self.scored.drain(..self.scored.len().saturating_sub(50));
        let settled: Vec<(String, Settled)> = bets
            .into_iter()
            .filter(|(_, s)| !s.fun || bonus)
            .map(|(key, s)| {
                let (staked, back, staked_halves, back_halves) = if s.fun { (0, 0, 0, 0) } else { (s.staked, s.back, s.staked_halves, s.back_halves) };
                (key, Settled { round: self.round, staked, back, staked_halves, back_halves, bonus, at: at_secs })
            })
            .collect();
        for (key, settled) in settled {
            let list = self.owed.entry(key).or_default();
            list.push(settled);
            list.drain(..list.len().saturating_sub(OWED_KEPT));
            self.unsaved = true;
        }
        self.forget_old(at_secs);
        self.laid = at + self.walrus.len() as u64 * WALRUS_MS + self.unseen * CARD_MS + RESULT_MS;
        (self.over, self.bonus, self.unseen, self.beat) = (true, bonus, 0, 0);
        self.phase = Phase::Betting;
        self.deadline = None;
        // Every hand is done: open this round, and seal the next.
        let (seats, plays) = (std::mem::take(&mut self.seated), std::mem::take(&mut self.plays));
        self.proof = self.secret.take().map(|secret| Proof { round, seal: secret.seal(round), secret: to_hex(&secret.open()), seats, plays });
        self.secret = (self.draw)().map(Secret::new);
        self.round = (self.dice)().max(1);
        self.third = None;
        self.changed();
    }

    fn forget_old(&mut self, now_secs: u64) {
        let had: usize = self.owed.values().map(Vec::len).sum();
        self.owed.retain(|_, list| {
            list.retain(|s| now_secs.saturating_sub(s.at) < OWED_DAYS * 86_400);
            !list.is_empty()
        });
        self.unsaved |= had != self.owed.values().map(Vec::len).sum::<usize>();
    }

    /// `key`'s app, on the PC `pc`, is here.
    pub fn seen(&mut self, key: &str, pc: &str, now: u64) {
        // Signed in since: what that PC was owed, and its seat, are the
        // account's.
        if key != pc {
            if let Some(mut list) = self.owed.remove(pc) {
                self.owed.entry(key.to_owned()).or_default().append(&mut list);
                self.unsaved = true;
                self.changed();
            }
            if let (Some(i), None) = (self.place_of(pc), self.place_of(key)) {
                if let Some(who) = &mut self.places[i].who {
                    key.clone_into(&mut who.key);
                    self.changed();
                }
            }
        }
        let Some(i) = self.place_of(key) else { return };
        if let Some(who) = &mut self.places[i].who {
            who.seen = now;
            if std::mem::take(&mut who.away) {
                self.changed();
            }
        }
    }

    /// What a friend's app asks for (`seen` and `tick` first, `tick` after).
    /// Anything that doesn't fit the table as it stands changes nothing.
    pub fn act(&mut self, key: &str, ask: Ask, now: u64) {
        if !self.friends.contains_key(key) {
            return;
        }
        match ask {
            Ask::Look => {}
            Ask::Sit { seat } => self.sit(key, seat, now),
            Ask::Leave => {
                if let Some(who) = self.place_of(key).and_then(|i| self.places[i].who.as_mut()) {
                    if !std::mem::replace(&mut who.left, true) {
                        self.changed();
                    }
                }
            }
            Ask::Bet { round, amount, fun, salt, unit, sides, third, halves } => {
                if self.phase != Phase::Betting || round != self.round || !(MIN_BET..=MAX_BET).contains(&amount) {
                    return;
                }
                if sides.iter().any(|n| *n != 0 && !(MIN_BET..=rules::SIDE_MAX).contains(n)) {
                    return;
                }
                // Chips meant for another week's bet: take nothing, and the
                // app gives it all back.
                let this = self.third(now);
                if !fun && sides[2] > 0 && third.unwrap_or(rules::SideKind::Bounty) != this {
                    return;
                }
                let Some(who) = self.place_of(key).and_then(|i| self.places[i].who.as_mut()) else { return };
                if who.bet.is_some() || who.gone {
                    return;
                }
                (who.bet, who.salt, who.left, who.misses) = (Some((amount, fun)), salt, false, 0);
                who.unit = unit;
                who.halves = halves;
                who.sides = if fun { [0; 3] } else { sides };
                self.third = Some(this);
                self.deadline.get_or_insert(now.max(self.laid) + BET_SECS * 1000);
                self.changed();
            }
            Ask::Pick { round, beat, play } => {
                if self.phase == Phase::Betting || round != self.round || beat != self.beat {
                    return;
                }
                let Some(place) = self.place_of(key).map(|i| &mut self.places[i]) else { return };
                let (Some(who), Some(spot)) = (&mut place.who, &place.spot) else { return };
                if who.pick.is_some() || !spot.may(play) {
                    return;
                }
                (who.pick, who.left) = (Some(play), false);
                self.changed();
            }
            Ask::React { what } => {
                let Some(who) = self.place_of(key).and_then(|i| self.places[i].who.as_mut()) else { return };
                if who.gone || who.reaction.is_some_and(|(.., at)| now.saturating_sub(at) < REACT_EVERY_MS) {
                    return;
                }
                self.reactions = self.reactions.wrapping_add(1);
                who.reaction = Some((what, self.reactions, now));
                self.changed();
            }
            Ask::Got { round } => {
                let Some(list) = self.owed.get_mut(key) else { return };
                let had = list.len();
                list.retain(|s| s.round != round);
                if list.len() == had {
                    return;
                }
                if list.is_empty() {
                    self.owed.remove(key);
                }
                self.unsaved = true;
                self.changed();
            }
        }
    }

    fn sit(&mut self, key: &str, seat: Option<usize>, now: u64) {
        // Already there: perhaps back from leaving.
        if let Some(who) = self.place_of(key).and_then(|i| self.places[i].who.as_mut()) {
            if who.left | who.gone {
                (who.left, who.gone, who.seen, who.misses) = (false, false, now, 0);
                self.changed();
            }
            return;
        }
        let free = |p: &Place| p.who.as_ref().is_none_or(|w| w.show || w.gone);
        let own = |p: &Place| p.who.as_ref().is_some_and(|w| w.show && w.key == key);
        let find = |fits: &dyn Fn(&Place) -> bool| self.places.iter().position(fits);
        let chosen = match seat {
            Some(i) => self.places.get(i).is_some_and(free).then_some(i),
            None => find(&own)
                .or_else(|| find(&|p| p.who.is_none()))
                .or_else(|| find(&|p| p.who.as_ref().is_some_and(|w| w.show)))
                .or_else(|| find(&free)),
        };
        let Some(chosen) = chosen else { return };
        // Their buddy sits once.
        for place in &mut self.places {
            if own(place) {
                *place = Place::default();
            }
        }
        let who = Sitter { key: key.to_owned(), seen: now, ..Sitter::default() };
        self.places[chosen] = Place { who: Some(who), spot: None, unit: Shells::ZERO };
        self.changed();
    }

    /// The third side bet of the round being bet on or played.
    fn third(&self, now: u64) -> rules::SideKind {
        self.third.unwrap_or_else(|| rules::SideKind::third_at(now / 1000))
    }

    /// The next time anything happens by itself.
    pub fn next_due(&self) -> Option<u64> {
        let quiet = self.places.iter().filter_map(|p| p.who.as_ref()).filter(|w| !w.show && !w.away && !w.gone).map(|w| w.seen + AWAY_SECS * 1000);
        quiet.chain(self.deadline).min()
    }

    /// The table as `key` may see it.
    pub fn answer(&self, key: &str, now: u64) -> Answer {
        if !self.friends.contains_key(key) {
            return Answer { word: Word::NoCard, ..Answer::default() };
        }
        let seats = self.places.iter().map(|p| self.chair(p, key, now)).collect();
        let owed = self.owed.get(key).into_iter().flatten().filter(|s| (now / 1000).saturating_sub(s.at) < OWED_DAYS * 86_400).copied().collect();
        Answer {
            word: Word::Ok,
            rev: self.rev,
            later: false,
            phase: self.phase,
            left_ms: self.deadline.map_or(0, |d| d.saturating_sub(now)),
            round: self.round,
            beat: self.beat,
            me: self.place_of(key).filter(|i| self.places[*i].who.as_ref().is_some_and(|w| !w.gone)),
            seats,
            walrus: self.walrus.clone(),
            over: self.over,
            bonus: self.bonus,
            owed,
            side_bets: true,
            third: Some(self.third(now)),
            seal: self.secret.as_ref().map(|s| s.seal(self.round)),
            // Under another name with a Bust bet in it: an app from before
            // would replay it without the Walrus drawing out, and call a
            // true round rigged. So it sees none, and counts it unchecked.
            proof: self.proof.clone().filter(|p| !p.seats.iter().any(|s| s.bust)),
            bust_proof: self.proof.clone().filter(|p| p.seats.iter().any(|s| s.bust)),
        }
    }

    fn chair(&self, place: &Place, asker: &str, now: u64) -> Chair {
        let Some(who) = &place.who else { return Chair::default() };
        let mut chair = Chair {
            key: self.friends.get(&who.key).cloned().unwrap_or_default(),
            you: who.key == asker,
            show: who.show,
            gone: who.gone,
            away: !who.show && who.absent(),
            ready: self.phase != Phase::Betting && who.pick.is_some(),
            reaction: who.reaction.filter(|(.., at)| now.saturating_sub(*at) < REACT_SHOW_MS).map(|(what, n, _)| Reaction { what, n }),
            ..Chair::default()
        };
        if let Some(spot) = &place.spot {
            if let Some(round) = &spot.table.round {
                chair.hands = round.hands.clone();
                (chair.asks, chair.insured) = (round.asks, round.insured);
                // What says something about the Walrus waits for everyone.
                if !self.over {
                    for hand in &mut chair.hands {
                        hand.outcome = hand.outcome.filter(|o| matches!(o, rules::Outcome::Bust | rules::Outcome::Surrender | rules::Outcome::EvenMoney));
                    }
                }
                if !who.show {
                    let gain = round.gain();
                    // Whole chips first, so an app from before, which reads
                    // only `gain`, is never out by more than the half.
                    let halves = 2 * gain.shells + gain.halves;
                    chair.gain = self.over.then_some(halves / 2);
                    chair.gain_chips = (self.over && round.half).then_some(gain.shells);
                    chair.gain_halves = if self.over { i32::try_from(gain.halves).unwrap_or(0) } else { 0 };
                    chair.half = round.half;
                    if self.phase == Phase::Betting {
                        (chair.past_bet, chair.past_unit) = (spot.bet, place.unit);
                    } else {
                        chair.bet = spot.bet;
                    }
                    chair.fun = spot.fun;
                    if chair.you {
                        chair.sides = round.sides.clone();
                        // Two star kings pay more if the Walrus has blackjack:
                        // not said before his card is turned.
                        if !self.over {
                            // And a Bust bet is this seat's copy of his hand, drawn
                            // out as soon as the seat is done: not said at all
                            // while the others can still act on it.
                            for side in &mut chair.sides {
                                match side.kind {
                                    rules::SideKind::Bounty => side.pays = side.pays.min(rules::STAR_KINGS),
                                    rules::SideKind::Bust => side.pays = 0,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        chair.unit = place.unit;
        if self.phase == Phase::Betting {
            if let Some((bet, fun)) = who.bet {
                (chair.bet, chair.fun, chair.unit) = (bet, fun, who.unit);
                if chair.you {
                    chair.sides = rules::SideKind::slots(self.third(now)).into_iter().zip(who.sides).filter(|s| s.1 > 0).map(|(kind, chips)| rules::Side { kind, chips, pays: 0 }).collect();
                }
            }
        }
        chair
    }
}

const FILE: &str = "friends-table.json";

/// What was kept. A damaged file is set aside. An error while it can't be
/// read (`dues::open`).
fn read_owed(dir: &Path) -> std::io::Result<Owed> {
    dues::open(dir, FILE)
}

fn save_owed(dir: &Path, owed: &Owed) -> std::io::Result<()> {
    dues::save(dir, FILE, owed)
}

/// A round's secret, from the system's own random numbers.
fn secret() -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).ok().map(|()| bytes)
}

/// The server's table.
pub struct Live {
    dir: PathBuf,
    game: Mutex<Game>,
    changed: Condvar,
    /// The time when it started, and a clock that can't be set back since.
    since: (u64, Instant),
    /// What is owed hasn't been read: the file is not written, and the server
    /// answers nothing about the table (`readable`).
    unread: AtomicBool,
}

impl Live {
    pub fn open(dir: impl Into<PathBuf>, dice: fn() -> u64) -> Live {
        let dir = dir.into();
        let start = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let game = Mutex::new(Game::new(Owed::new(), start, dice, secret));
        let live = Live { dir, game, changed: Condvar::new(), since: (start, Instant::now()), unread: AtomicBool::new(true) };
        live.readable();
        live
    }

    /// Has what is owed been read? Tried again if not.
    pub fn readable(&self) -> bool {
        let mut game = self.locked();
        if self.unread.load(Ordering::SeqCst) {
            if let Ok(owed) = read_owed(&self.dir) {
                game.owed = owed;
                self.unread.store(false, Ordering::SeqCst);
            }
        }
        !self.unread.load(Ordering::SeqCst)
    }

    fn now(&self) -> u64 {
        self.since.0 + self.since.1.elapsed().as_millis() as u64
    }

    fn locked(&self) -> MutexGuard<'_, Game> {
        self.game.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Change the table, then write down what is owed and wake who waits.
    fn with<T>(&self, game: &mut Game, change: impl FnOnce(&mut Game) -> T) -> T {
        let rev = game.rev;
        let out = change(game);
        // Kept in memory if it can't be written now: the next change has it.
        if game.unsaved && !self.unread.load(Ordering::SeqCst) && save_owed(&self.dir, &game.owed).is_ok() {
            game.unsaved = false;
        }
        if game.rev != rev {
            self.changed.notify_all();
        }
        out
    }

    /// `POST /table`: `key`'s app, on the PC `pc`, asks. `friends`: everyone
    /// with a buddy to show.
    pub fn ask(&self, key: &str, pc: &str, friends: Friends, ask: Ask) -> Answer {
        let mut game = self.locked();
        self.with(&mut game, |game| {
            let now = self.now();
            game.set_friends(friends);
            game.tick(now);
            game.seen(key, pc, now);
            game.act(key, ask, now);
            game.tick(now);
            game.answer(key, now)
        })
    }

    /// `GET /table`: the table once its revision is no longer `had`, or after
    /// `HOLD_SECS`, or at once without `had`.
    pub fn watch(&self, key: &str, pc: &str, friends: Friends, had: Option<u64>, stopping: &AtomicBool) -> Answer {
        let mut game = self.locked();
        self.with(&mut game, |game| {
            let now = self.now();
            game.set_friends(friends);
            game.tick(now);
            game.seen(key, pc, now);
            game.tick(now);
        });
        let start = Instant::now();
        let hold = Duration::from_secs(HOLD_SECS);
        while had == Some(game.rev) && game.friends.contains_key(key) && start.elapsed() < hold && !stopping.load(Ordering::SeqCst) {
            let due = game.next_due().map_or(hold, |d| Duration::from_millis(d.saturating_sub(self.now())));
            let pause = due.min(LOOK_EVERY).min(hold.saturating_sub(start.elapsed())).max(Duration::from_millis(1));
            game = self.changed.wait_timeout(game, pause).unwrap_or_else(|e| e.into_inner()).0;
            self.with(&mut game, |game| game.tick(self.now()));
        }
        game.answer(key, self.now())
    }

    /// Rounds scored since last asked (`Game::take_scored`).
    pub fn take_scored(&self) -> Vec<(u64, String, i32)> {
        self.locked().take_scored()
    }

    /// Keys of the friends at the table (for the lineup).
    pub fn sitting(&self) -> BTreeSet<String> {
        let mut game = self.locked();
        self.with(&mut game, |game| {
            game.tick(self.now());
            game.sitting()
        })
    }
}

#[cfg(test)]
mod tests;

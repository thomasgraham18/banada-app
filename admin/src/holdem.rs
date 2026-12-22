//! The friends' table of Igloo Hold'em (`banada_core::holdem`): one table of
//! six seats, a lobby and one sit-and-go at a time. Only the site server has it.
//!
//! The table itself (`Room`) is in memory: a restart takes it away, and each
//! app gets back a buy-in for a game that never ended. Only what finished games
//! came to goes to disk (`ledger`, `usage\holdem.json`, never served), all of
//! a game's in one write; nobody is told of a due before it is there.
//!
//! `Room` has no clock of its own: it is told the time (`now`, milliseconds
//! since 1970) and does everything that is due by then, each at its own time.
//! `live` puts it behind a lock, which is never held together with the
//! lineup's, and lets questions wait for a change.
//!
//! **The cards:** the deck and the hole cards stay inside `holdem::Hand`; what
//! leaves it is what `holdem::table` and `holdem::mine` give (`answer`).
//! Nothing here is logged.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use banada_core::{
    buddy::Temper,
    gamenight_result::{Finished, NightGame},
    holdem::{
        self, best, below, decide, Ask, Category, Deck, Emote, Game, GameEnd, Gesture, Kind, Mark, Move, Rng, Shown, Style, Who,
        LATE_HANDS, REGULARS, SEATS,
    },
    table::{AWAY_SECS, REACT_EVERY_MS},
};

use self::ledger::{Entrant, Ledger, Record};

mod answer;
mod ledger;
mod live;
#[cfg(test)]
mod tests;

pub use live::Live;

/// A friend's turn, and what each card just laid adds to anybody's.
pub const TURN_MS: u64 = 20_000;
pub const CARD_MS: u64 = 450;
/// The turn of a seat whose friend isn't there.
pub const AWAY_TURN_MS: u64 = 700;
/// A buddy thinks this long, at random: it says nothing about its cards.
pub const THINK_MS: (u64, u64) = (1200, 2800);
/// Before a street: while there is betting, and in a runout.
pub const STREET_MS: u64 = 900;
pub const RUNOUT_MS: u64 = 1500;
/// The winner of a hand everyone else folded may show.
pub const CHOOSE_MS: u64 = 5000;
pub const SHOWDOWN_MS: u64 = 6000;
pub const AFTER_CHOICE_MS: u64 = 2500;
/// From the second friend's seat to the first deal.
pub const LOBBY_MS: u64 = 30_000;
/// A queued friend's seat in the next lobby is kept this long.
pub const RESERVED_MS: u64 = 45_000;
/// With no friend with chips there for this long, the game ends.
pub const ALONE_MS: u64 = 300_000;
const DEAL_AGAIN_MS: u64 = 1000;
const WRITE_AGAIN_MS: u64 = 5000;
/// A chips game is filled with buddies up to this many seats.
const FILL_TO: usize = 4;
const AWAY_MS: u64 = AWAY_SECS * 1000;

/// One friend with a buddy to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pal {
    /// The key apps know them by.
    pub key: String,
    pub temper: Temper,
    /// 0 to 3.
    pub skill: u8,
}

impl Pal {
    fn who(&self, real: bool) -> Who {
        Who { key: self.key.clone(), real, temper: self.temper, skill: self.skill }
    }
}

/// Everyone who may sit, by their key on this site.
pub type Friends = BTreeMap<String, Pal>;

/// Random words; `None` when the system has none.
pub type Dice = fn() -> Option<u64>;

/// A friend in a seat.
#[derive(Clone)]
struct Sitter {
    /// Their key on this site.
    site: String,
    ticket: u64,
    seen: u64,
    /// Not heard from for `AWAY_SECS`.
    away: bool,
    /// Said `Leave`.
    left: bool,
    /// Since when `away` or `left`.
    absent_at: u64,
    /// What, its number, and when.
    reaction: Option<(Emote, u32, u64)>,
}

impl Sitter {
    fn absent(&self, friends: &Friends) -> bool {
        self.away || self.left || !friends.contains_key(&self.site)
    }
}

/// The game being played.
struct Play {
    game: Game,
    marks: [Vec<Mark>; SEATS],
    /// What the winner of this hand chose to show.
    chose: [u8; SEATS],
    /// The buddy that moved last, if it moved a little.
    tell: Option<(usize, Gesture)>,
    /// Every friend is out: no more hands.
    finishing: bool,
}

enum Stage {
    Lobby { start: Option<u64> },
    Acting { since: u64, cards: u64, think: u64 },
    /// A street is due.
    Dealing { until: u64 },
    Choosing { until: u64 },
    Shown { until: u64 },
    /// The game is over and not yet written down.
    Settling { retry: u64, record: Record },
}

pub struct Room {
    dir: PathBuf,
    friends: Friends,
    dice: Dice,
    /// The site's clock from seconds since 1970, for days and months.
    clock: fn(u64) -> u64,
    rev: u64,
    /// The latest time seen to.
    at: u64,
    /// The game being played, or the coming one.
    number: u64,
    kind: Option<Kind>,
    /// The friends' seats; in a game, the other seats taken are buddies.
    seats: [Option<Sitter>; SEATS],
    play: Option<Play>,
    stage: Stage,
    /// In the lobby: seats kept for those who queued, and until when.
    reserved: [Option<(String, u64)>; SEATS],
    queue: Vec<String>,
    /// Since when no friend with chips has been there.
    alone_since: Option<u64>,
    last: Option<GameEnd>,
    reactions: u32,
    ledger: Ledger,
    /// When the game being played began, and finished ones for Game Night.
    started: u64,
    finished: Vec<Finished>,
    /// `ledger` has changed since it was written down.
    unsaved: bool,
}

impl Room {
    /// An empty table. `dir`: where the ledger is. `rev`: where the revisions
    /// and game numbers start (not where they started last time). An error
    /// while the ledger can't be read: no table then.
    pub fn new(dir: impl Into<PathBuf>, rev: u64, dice: Dice, clock: fn(u64) -> u64) -> std::io::Result<Room> {
        let dir = dir.into();
        Ok(Room {
            ledger: Ledger::open(&dir)?,
            dir,
            friends: Friends::new(),
            dice,
            clock,
            rev,
            at: 0,
            number: rev.max(1),
            kind: None,
            seats: Default::default(),
            play: None,
            stage: Stage::Lobby { start: None },
            reserved: Default::default(),
            queue: Vec::new(),
            alone_since: None,
            last: None,
            reactions: 0,
            started: 0,
            finished: Vec::new(),
            unsaved: false,
        })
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

    fn seat_of(&self, key: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.site == key))
    }

    /// Friends at the table (for the lineup).
    pub fn sitting(&self) -> BTreeSet<String> {
        let chips = |i: usize| self.play.as_ref().is_none_or(|p| p.game.stacks()[i] > 0);
        let there = |(i, s): (usize, &Option<Sitter>)| s.as_ref().filter(|s| !s.absent(&self.friends) && chips(i)).map(|s| s.site.clone());
        self.seats.iter().enumerate().filter_map(there).collect()
    }

    /// The chips games that ended since last asked.
    pub fn take_finished(&mut self) -> Vec<Finished> {
        std::mem::take(&mut self.finished)
    }

    /// Who holds the Lucky Tusk, by their key on this site.
    pub fn tusk(&self) -> Option<String> {
        self.ledger.tusk.clone()
    }

    // ------------------------------------------------------------- Chance

    /// A number under `n`, or 0 should the system have nothing. Not for cards.
    fn pick(&self, n: usize) -> usize {
        below(n as u32, &mut || (self.dice)()).unwrap_or(0) as usize
    }

    /// A deck from the system's randomness, or no deal now.
    fn deck(&self) -> Option<Deck> {
        Deck::shuffled(&mut |n| below(n, &mut || (self.dice)()))
    }

    // -------------------------------------------------------------- Clock

    /// Do everything that is due by `now`, in order, each at its own time.
    pub fn tick(&mut self, now: u64) {
        // Far more than a game abandoned for days has in it.
        for _ in 0..100_000 {
            let Some(due) = self.next_due().filter(|&d| d <= now) else { break };
            // A write that failed is tried now, not once for every time missed.
            let at = if matches!(self.stage, Stage::Settling { .. }) { now } else { due };
            self.step(at.max(self.at));
        }
        self.step(now.max(self.at));
        if self.unsaved && self.ledger.save(&self.dir).is_ok() {
            self.unsaved = false;
        }
    }

    /// The next time anything happens by itself.
    pub fn next_due(&self) -> Option<u64> {
        if let Stage::Settling { retry, .. } = &self.stage {
            return Some(*retry);
        }
        let stage = match &self.stage {
            Stage::Lobby { start } => *start,
            Stage::Acting { .. } => self.turn_ends(),
            Stage::Dealing { until } | Stage::Choosing { until } | Stage::Shown { until } => Some(*until),
            Stage::Settling { .. } => None,
        };
        let quiet = self.seats.iter().flatten().filter(|s| !s.away).map(|s| s.seen + AWAY_MS);
        let kept = self.reserved.iter().flatten().map(|r| r.1);
        let alone = self.alone_since.map(|since| since + ALONE_MS);
        quiet.chain(kept).chain(alone).chain(stage).min()
    }

    fn step(&mut self, at: u64) {
        self.at = at;
        if matches!(self.stage, Stage::Settling { retry, .. } if retry <= at) {
            self.write(at);
        }
        if matches!(self.stage, Stage::Settling { .. }) {
            return;
        }
        self.presence(at);
        match self.stage {
            Stage::Lobby { .. } => self.lobby(at),
            Stage::Acting { .. } if self.turn_ends().is_some_and(|d| d <= at) => self.time_up(at),
            Stage::Dealing { until } if until <= at => self.street(at),
            Stage::Choosing { until } if until <= at => {
                self.stage = Stage::Shown { until: at + AFTER_CHOICE_MS };
                self.changed();
            }
            Stage::Shown { until } if until <= at => self.after_hand(at),
            _ => {}
        }
        self.alone(at);
    }

    /// Who is away; in the lobby, whose seat is free.
    fn presence(&mut self, at: u64) {
        let lobby = self.play.is_none();
        let mut changed = false;
        for seat in &mut self.seats {
            let Some(who) = seat else { continue };
            if !who.away && at >= who.seen + AWAY_MS {
                who.away = true;
                if !who.left {
                    who.absent_at = who.seen + AWAY_MS;
                }
                changed = true;
            }
            // The ticket goes with the seat, so the app takes its hold back.
            if lobby && who.absent(&self.friends) {
                *seat = None;
                changed = true;
            }
        }
        if changed {
            self.changed();
        }
    }

    fn alone(&mut self, at: u64) {
        let Some(play) = &self.play else {
            self.alone_since = None;
            return;
        };
        if matches!(self.stage, Stage::Settling { .. }) {
            return;
        }
        let stacks = play.game.stacks();
        let there = |i: usize| self.seats[i].as_ref().is_some_and(|s| !s.absent(&self.friends)) && stacks[i] > 0;
        if (0..SEATS).any(there) {
            self.alone_since = None;
        } else if at >= *self.alone_since.get_or_insert(at) + ALONE_MS {
            self.finish(at);
        }
    }

    // -------------------------------------------------------------- Lobby

    fn lobby(&mut self, at: u64) {
        let mut changed = false;
        for kept in &mut self.reserved {
            if kept.as_ref().is_some_and(|(key, until)| *until <= at || !self.friends.contains_key(key)) {
                *kept = None;
                changed = true;
            }
        }
        let seated = self.seats.iter().flatten().count();
        if seated == 0 && self.kind.take().is_some() {
            changed = true;
        }
        let Stage::Lobby { start } = &mut self.stage else { return };
        if seated < 2 {
            changed |= start.take().is_some();
        } else if start.is_none() {
            *start = Some(at + LOBBY_MS);
            changed = true;
        }
        let due = start.is_some_and(|s| s <= at);
        if changed {
            self.changed();
        }
        if due {
            self.start(at);
        }
    }

    /// The first deal.
    fn start(&mut self, at: u64) {
        let Some(deck) = self.deck() else {
            self.stage = Stage::Lobby { start: Some(at + DEAL_AGAIN_MS) };
            return;
        };
        let mut who: [Option<Who>; SEATS] = std::array::from_fn(|i| Some(self.friends.get(&self.seats[i].as_ref()?.site)?.who(true)));
        if self.kind == Some(Kind::Chips) {
            let mut free: Vec<&Pal> = self.friends.iter().filter(|(site, _)| self.seat_of(site).is_none()).map(|(_, p)| p).collect();
            while !free.is_empty() && who.iter().flatten().count() < FILL_TO {
                let Some(seat) = who.iter_mut().find(|w| w.is_none()) else { break };
                *seat = Some(free.remove(self.pick(free.len())).who(false));
            }
        }
        let taken: Vec<usize> = (0..SEATS).filter(|&i| who[i].is_some()).collect();
        let Some(button) = taken.get(self.pick(taken.len())).copied() else { return };
        let Some(mut game) = Game::new(who, button) else { return };
        if !game.next_hand(deck) {
            return;
        }
        self.play = Some(Play { game, marks: Default::default(), chose: [0; SEATS], tell: None, finishing: false });
        self.started = at / 1000;
        self.reserved = Default::default();
        self.advance(at, 2 * taken.len() as u64);
    }

    // --------------------------------------------------------------- Game

    /// When the seat to act has its move made for it.
    fn turn_ends(&self) -> Option<u64> {
        let Stage::Acting { since, cards, think } = self.stage else { return None };
        let seat = self.play.as_ref()?.game.hand()?.turn()?;
        let laid = cards * CARD_MS;
        let Some(who) = &self.seats[seat] else { return Some(since + think + laid) };
        let full = since + TURN_MS + laid;
        if !who.absent(&self.friends) {
            return Some(full);
        }
        // Counted from when they went, so coming and going gains no time.
        let from = if who.away || who.left { who.absent_at.max(since) } else { since };
        Some(full.min(from + AWAY_TURN_MS + laid))
    }

    /// What is next in the hand, `cards` just having been laid.
    fn advance(&mut self, at: u64, cards: u64) {
        let Some(hand) = self.play.as_ref().and_then(|p| p.game.hand()) else { return };
        if hand.turn().is_some() {
            let think = THINK_MS.0 + self.pick((THINK_MS.1 - THINK_MS.0 + 1) as usize) as u64;
            self.stage = Stage::Acting { since: at, cards, think };
        } else if hand.waiting_for_street() {
            let wait = if hand.no_more_betting() { RUNOUT_MS } else { STREET_MS };
            self.stage = Stage::Dealing { until: at + wait };
        } else {
            self.hand_over(at);
        }
        self.changed();
    }

    /// The turn ran out, or it is a buddy's.
    fn time_up(&mut self, at: u64) {
        let Some(play) = &self.play else { return };
        let Some(hand) = play.game.hand() else { return };
        let Some(seat) = hand.turn() else { return };
        let resting = if hand.legal(seat).check { Move::Check } else { Move::Fold };
        let (mut mv, mut tell) = (resting, None);
        if let (None, Some(who), Some(seed)) = (&self.seats[seat], play.game.who(seat), (self.dice)()) {
            // A buddy gets what a player gets, and no more.
            let view = holdem::table(hand, play.game.hand_no(), &Shown::of(hand, [0; SEATS]));
            let thought = decide(&view, &holdem::mine(hand, seat), &Style::of(who), &mut Rng::new(seed));
            (mv, tell) = (thought.play, thought.tell);
        }
        let Some(play) = &mut self.play else { return };
        if play.game.play(seat, mv).is_err() && play.game.play(seat, resting).is_err() {
            return;
        }
        play.tell = tell.map(|g| (seat, g));
        self.advance(at, 0);
    }

    fn street(&mut self, at: u64) {
        let Some(hand) = self.play.as_mut().and_then(|p| p.game.hand_mut()) else { return };
        let had = hand.board().len();
        if !hand.next_street() {
            return;
        }
        let laid = (hand.board().len() - had) as u64;
        self.advance(at, laid);
    }

    /// The pots are shared, the feats noted, and the hand is left to be seen.
    fn hand_over(&mut self, at: u64) {
        let Some(play) = &mut self.play else { return };
        play.game.settle();
        let Some(hand) = play.game.hand() else { return };
        let Some(outcome) = hand.outcome() else { return };
        let live = |i: usize| hand.seat(i).is_some_and(|s| s.live());
        for seat in (0..SEATS).filter(|&i| self.seats[i].is_some() && live(i)) {
            let cards = [holdem::mine(hand, seat).cards, hand.board().to_vec()].concat();
            if cards.len() < 5 {
                continue;
            }
            let category = best(&cards).rank.category();
            let alone = !outcome.showdown && outcome.won[seat] > 0;
            for (mark, won) in [
                (Mark::NorthernLights, category == Category::StraightFlush),
                (Mark::StoneFace, alone && hand.board().len() == 5 && category < Category::Pair),
            ] {
                if won && !play.marks[seat].contains(&mark) {
                    play.marks[seat].push(mark);
                }
            }
        }
        let showdown = outcome.showdown;
        let winner = (0..SEATS).find(|&i| live(i)).filter(|_| !showdown);
        play.finishing = !(0..SEATS).any(|i| play.game.who(i).is_some_and(|w| w.real) && play.game.stacks()[i] > 0);
        let chooses = winner.is_some_and(|w| self.seats[w].as_ref().is_some_and(|s| !s.absent(&self.friends)));
        self.stage = if chooses {
            Stage::Choosing { until: at + CHOOSE_MS }
        } else {
            Stage::Shown { until: at + if showdown { SHOWDOWN_MS } else { AFTER_CHOICE_MS } }
        };
    }

    /// The next hand, or the end.
    fn after_hand(&mut self, at: u64) {
        let Some(play) = &self.play else { return };
        if play.finishing || play.game.over() {
            self.finish(at);
            return;
        }
        let Some(deck) = self.deck() else {
            self.stage = Stage::Shown { until: at + DEAL_AGAIN_MS };
            return;
        };
        let Some(play) = &mut self.play else { return };
        if !play.game.next_hand(deck) {
            return;
        }
        play.chose = [0; SEATS];
        play.tell = None;
        let dealt = play.game.stacks().iter().filter(|&&s| s > 0).count() as u64;
        self.advance(at, 2 * dealt);
    }

    fn finish(&mut self, at: u64) {
        let (Some(play), Some(kind)) = (&mut self.play, self.kind) else { return };
        play.game.end_by_stack();
        let Some(result) = play.game.result() else { return };
        let entrants = result
            .into_iter()
            .map(|f| {
                let sitter = self.seats[f.seat].as_ref();
                let knockouts = f.knocked.iter().filter(|&&s| play.game.who(s).is_some_and(|w| w.real)).count() as u8;
                Entrant {
                    site: sitter.map(|s| s.site.clone()),
                    key: f.who.key,
                    ticket: sitter.map_or(0, |s| s.ticket),
                    dealt: f.dealt,
                    knockouts,
                    marks: std::mem::take(&mut play.marks[f.seat]),
                }
            })
            .collect();
        let secs = at / 1000;
        let record = Record { game: self.number, kind, at: secs, local: (self.clock)(secs), entrants };
        self.stage = Stage::Settling { retry: at, record };
        self.alone_since = None;
        self.changed();
        self.write(at);
    }

    /// Write the game down, all of it at once; only then is anyone told.
    fn write(&mut self, at: u64) {
        let Stage::Settling { retry, record } = &mut self.stage else { return };
        let mut next = self.ledger.clone();
        let end = next.apply(record);
        if next.save(&self.dir).is_err() {
            *retry = at + WRITE_AGAIN_MS;
            return;
        }
        // For Game Night: chips games only, and the best-placed friend wins.
        if record.kind == Kind::Chips {
            let players: Vec<String> = record.entrants.iter().filter(|e| e.dealt).filter_map(|e| e.site.clone()).collect();
            if players.len() >= 2 {
                let winners = players.iter().take(1).cloned().collect();
                self.finished.push(Finished { game: NightGame::Holdem, started: self.started, ended: record.at, players, winners, moment: None, pot: false });
            }
        }
        self.ledger = next;
        self.unsaved = false;
        self.last = Some(end);
        self.open_lobby(at);
    }

    fn open_lobby(&mut self, at: u64) {
        self.play = None;
        self.seats = Default::default();
        self.kind = None;
        self.number = at.max(self.number + 1);
        self.stage = Stage::Lobby { start: None };
        self.alone_since = None;
        self.queue.retain(|k| self.friends.contains_key(k));
        let next = self.queue.len().min(SEATS);
        let mut waiting = self.queue.drain(..next);
        self.reserved = std::array::from_fn(|_| waiting.next().map(|key| (key, at + RESERVED_MS)));
        drop(waiting);
        self.changed();
    }

    // -------------------------------------------------------------- Asking

    /// Signed in since: what the PC `pc` was owed, and its seat, are the
    /// account's (`key`). Before `tick`, which would take `pc` for gone.
    pub fn takeover(&mut self, key: &str, pc: &str) {
        if key == pc {
            return;
        }
        if self.ledger.rename(pc, key) {
            self.unsaved = true;
            self.changed();
        }
        if let Stage::Settling { record, .. } = &mut self.stage {
            record.rename(pc, key, self.friends.get(key));
        }
        if self.queued(pc) {
            // Waiting already as the account: once is enough.
            if self.queued(key) {
                self.unqueue(pc);
            } else {
                for waiting in self.queue.iter_mut().chain(self.reserved.iter_mut().flatten().map(|r| &mut r.0)) {
                    if waiting == pc {
                        key.clone_into(waiting);
                    }
                }
            }
            self.changed();
        }
        let (Some(seat), None) = (self.seat_of(pc), self.seat_of(key)) else { return };
        if let Some(who) = &mut self.seats[seat] {
            key.clone_into(&mut who.site);
        }
        if let (Some(play), Some(pal)) = (&mut self.play, self.friends.get(key).cloned()) {
            play.game.swap(seat, pal.who(true));
            self.replace_buddy(seat, &pal.key);
        }
        self.changed();
    }

    /// `key`'s app is here.
    pub fn heard(&mut self, key: &str, now: u64) {
        let Some(i) = self.seat_of(key) else { return };
        if let Some(who) = &mut self.seats[i] {
            who.seen = now;
            if std::mem::take(&mut who.away) {
                self.changed();
            }
        }
    }

    /// What a friend's app asks for (`takeover`, `tick` and `heard` first,
    /// `tick` after). Anything that doesn't fit the table as it stands changes
    /// nothing.
    pub fn act(&mut self, key: &str, ask: Ask, now: u64) {
        if !self.friends.contains_key(key) {
            return;
        }
        match ask {
            Ask::Look => {}
            Ask::Sit { game, ticket, kind, seat } => {
                if game != self.number || ticket == 0 || !kind.allowed() || self.seat_of(key).is_some() {
                    return;
                }
                if self.play.is_none() {
                    self.sit(key, ticket, kind, seat, now);
                } else {
                    self.sit_late(key, ticket, kind, now);
                }
            }
            Ask::Back => {
                let Some(who) = self.seat_of(key).and_then(|i| self.seats[i].as_mut()) else { return };
                who.seen = now;
                if std::mem::take(&mut who.left) | std::mem::take(&mut who.away) {
                    self.changed();
                }
            }
            Ask::Leave => self.leave(key, now),
            Ask::Queue { on } => self.queue_up(key, on),
            Ask::Deal { game } => {
                let seated = self.seats.iter().flatten().count();
                if let Stage::Lobby { start } = &mut self.stage {
                    if game == self.number && seated >= 2 && self.seats.iter().flatten().any(|s| s.site == key) {
                        *start = Some(now);
                        self.changed();
                    }
                }
            }
            Ask::Move { game, hand, step, play } => self.make(key, game, hand, step, play, now),
            Ask::Show { game, hand, cards } => {
                let Stage::Choosing { .. } = self.stage else { return };
                let Some(seat) = self.seat_of(key) else { return };
                let Some(playing) = &mut self.play else { return };
                let won = playing.game.hand().is_some_and(|h| h.seat(seat).is_some_and(|s| s.live()));
                if game != self.number || hand != playing.game.hand_no() || !won {
                    return;
                }
                playing.chose[seat] = cards & (Shown::FIRST | Shown::SECOND);
                self.stage = Stage::Shown { until: now + AFTER_CHOICE_MS };
                self.changed();
            }
            Ask::React { what } => {
                let n = self.reactions.wrapping_add(1);
                let Some(who) = self.seat_of(key).and_then(|i| self.seats[i].as_mut()) else { return };
                if who.reaction.is_some_and(|(.., at)| now.saturating_sub(at) < REACT_EVERY_MS) {
                    return;
                }
                who.reaction = Some((what, n, now));
                self.reactions = n;
                self.changed();
            }
            Ask::Got { ticket } => {
                if self.ledger.got(key, ticket) {
                    self.unsaved = true;
                    self.changed();
                }
            }
        }
    }

    fn sit(&mut self, key: &str, ticket: u64, kind: Kind, seat: Option<usize>, now: u64) {
        if self.kind.is_some_and(|k| k != kind) {
            return;
        }
        let empty = |i: usize| self.seats.get(i).is_some_and(Option::is_none);
        let mine = |i: usize| self.reserved[i].as_ref().is_some_and(|r| r.0 == key);
        let free = |i: usize| empty(i) && (self.reserved[i].is_none() || mine(i));
        let chosen = match seat {
            Some(i) => (i < SEATS && free(i)).then_some(i),
            None => (0..SEATS).find(|&i| mine(i) && empty(i)).or_else(|| (0..SEATS).find(|&i| free(i))),
        };
        let Some(chosen) = chosen else { return };
        self.unqueue(key);
        self.seats[chosen] = Some(Sitter { site: key.to_owned(), ticket, seen: now, away: false, left: false, absent_at: 0, reaction: None });
        self.kind = Some(kind);
        self.changed();
    }

    /// May `key` still take a seat in the game being played?
    fn may_sit_late(&self, key: &str) -> bool {
        let Some(play) = &self.play else { return false };
        let open = !matches!(self.stage, Stage::Settling { .. }) && !play.finishing && !play.game.over();
        open && play.game.hand_no() <= LATE_HANDS && self.seat_of(key).is_none() && (0..SEATS).any(|i| play.game.who(i).is_none())
    }

    fn sit_late(&mut self, key: &str, ticket: u64, kind: Kind, now: u64) {
        if self.kind != Some(kind) || !self.may_sit_late(key) {
            return;
        }
        let (Some(play), Some(pal)) = (&mut self.play, self.friends.get(key).cloned()) else { return };
        let Some(seat) = play.game.late_seat(pal.who(true)) else { return };
        self.seats[seat] = Some(Sitter { site: key.to_owned(), ticket, seen: now, away: false, left: false, absent_at: 0, reaction: None });
        self.replace_buddy(seat, &pal.key);
        self.unqueue(key);
        self.changed();
    }

    /// The friend in `seat` is here themselves: their buddy's seat, if it has
    /// one, keeps its chips and becomes somebody else's.
    fn replace_buddy(&mut self, seat: usize, public: &str) {
        let Some(game) = self.play.as_ref().map(|p| &p.game) else { return };
        let theirs = |i: &usize| *i != seat && game.who(*i).is_some_and(|w| !w.real && w.key == public);
        let Some(buddy) = (0..SEATS).find(theirs) else { return };
        let there = |key: &str| (0..SEATS).any(|i| game.who(i).is_some_and(|w| w.key == key));
        let free: Vec<Who> = self
            .friends
            .iter()
            .filter(|(site, p)| !there(&p.key) && self.seat_of(site).is_none())
            .map(|(_, p)| p.who(false))
            .collect();
        let made_up: Vec<Who> = REGULARS.iter().filter(|r| !there(r.key)).map(|r| r.who()).collect();
        let among = if free.is_empty() { made_up } else { free };
        let Some(who) = among.get(self.pick(among.len())).cloned() else { return };
        if let Some(play) = &mut self.play {
            play.game.swap(buddy, who);
            play.tell = play.tell.filter(|t| t.0 != buddy);
        }
    }

    fn leave(&mut self, key: &str, now: u64) {
        if self.unqueue(key) {
            self.changed();
        }
        let Some(i) = self.seat_of(key) else { return };
        if self.play.is_none() {
            self.seats[i] = None;
            self.changed();
        } else if let Some(who) = &mut self.seats[i] {
            if !who.left {
                who.left = true;
                if !who.away {
                    who.absent_at = now;
                }
                self.changed();
            }
        }
    }

    /// Out of the queue and any kept seat. True if they were in either.
    fn unqueue(&mut self, key: &str) -> bool {
        let had = self.queued(key);
        self.queue.retain(|k| k != key);
        for kept in &mut self.reserved {
            if kept.as_ref().is_some_and(|r| r.0 == key) {
                *kept = None;
            }
        }
        had
    }

    fn queued(&self, key: &str) -> bool {
        self.queue.iter().any(|k| k == key) || self.reserved.iter().flatten().any(|r| r.0 == key)
    }

    fn queue_up(&mut self, key: &str, on: bool) {
        if !on {
            if self.unqueue(key) {
                self.changed();
            }
        } else if !self.queued(key) && (self.play.is_some() || self.seat_of(key).is_none()) {
            self.queue.push(key.to_owned());
            self.changed();
        }
    }

    fn make(&mut self, key: &str, game: u64, hand_no: u32, step: u32, mv: Move, now: u64) {
        let Stage::Acting { .. } = self.stage else { return };
        let Some(seat) = self.seat_of(key) else { return };
        let Some(play) = &mut self.play else { return };
        let fits = play.game.hand().is_some_and(|h| h.step() == step && h.turn() == Some(seat));
        if game != self.number || hand_no != play.game.hand_no() || !fits || play.game.play(seat, mv).is_err() {
            return;
        }
        play.tell = None;
        if let Some(who) = &mut self.seats[seat] {
            who.left = false;
        }
        self.advance(now, 0);
    }
}

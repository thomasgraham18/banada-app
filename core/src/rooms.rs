//! The friends' table that chess, the board game and the small games share.
//!
//! A game is only its rules (`Rules`) and, in the app, one screen. A `Room`
//! does the rest: who sits where, buddies in empty seats, turns that run out,
//! leaving, what each seat may see, and the report when it is over. The site
//! server keeps the friends' rooms; a solo game is the same `Room` on the
//! player's own PC.
//!
//! **Hidden things** (hands, dice, ships, the word to draw) stay inside the
//! rules' state. Only `Rules::view` leaves a room, one seat's worth at a time.
//! A state is never `Debug`, and is saved only where nothing serves it.
//!
//! A room has no clock and no randomness of its own: it is told the time
//! (`now`, milliseconds since 1970) and handed dice.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::{
    buddy::Temper,
    gamenight_result::{Finished, Moment, NightGame},
    pot::{self, Buy, Due, Pot, Shells},
};

mod games;
pub mod igloo21;
#[cfg(test)]
mod tests;
mod wire;

pub use games::{kind, KINDS};
pub use wire::*;

/// A buddy thinks this long before it moves.
pub const BOT_MS: u64 = 1200;
/// An away friend's turn, moved for them.
pub const AWAY_MS: u64 = 1500;
/// A turn at a pot table of a game with no turn time of its own.
const POT_TURN_SECS: u32 = 60;
/// Turns run out in a row before a pot seat is out.
const MOST_MISSED: u8 = 3;
/// Who plays for a friend when nothing is known of their buddy.
const PLAIN: BotStyle = BotStyle { temper: Temper::Sleepy, skill: 1 };

/// A number under `n` (`n` is at least 1).
pub type Dice<'a> = dyn FnMut(u32) -> u32 + 'a;

/// How a buddy plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotStyle {
    pub temper: Temper,
    /// 0 to 3, by the buddy's age.
    pub skill: u8,
}

/// A game's standout moment, by seat (`Moment` says it by key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    pub word: &'static str,
    pub about: usize,
    pub by: Option<usize>,
    pub n: u32,
}

/// One game's rules. `Self` is the whole state, secrets included.
pub trait Rules: Serialize + DeserializeOwned + Send + Sized + 'static {
    const GAME: NightGame;
    /// The name on screen.
    const NAME: &'static str;
    const MIN_SEATS: usize;
    const MAX_SEATS: usize;
    /// The buddies "Against buddies" sits down beside the player.
    const SOLO_BUDDIES: usize = 1;
    /// The most seats buddies fill a table up to. 0: friends only, buddies
    /// never sit.
    const FILL_SEATS: usize = Self::MAX_SEATS;
    /// A turn's time, after which the seat's buddy moves for it. `None`: no
    /// limit from the room (a day-long game, or one with its own clock). Nor
    /// is there one with a single friend at the table: nobody is kept waiting.
    const TURN_SECS: Option<u32>;
    /// May friends play it for shells (`crate::pot`)?
    const POT: Pot = Pot::Never;
    /// A turn at a pot table, for a game with no `TURN_SECS`.
    const POT_TURN: u32 = POT_TURN_SECS;
    /// Friends without a seat are sent `view(None)` and may watch.
    const WATCHABLE: bool = false;

    type Move: Serialize + DeserializeOwned;
    type View: Serialize + DeserializeOwned;

    /// `options`: what the host picked when opening (`null` for none, and
    /// read leniently: it comes from an app).
    fn new(seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Self;
    /// This game is played over days: kept for a month, and a friend may have
    /// several. No room turn limit applies.
    fn slow(&self) -> bool {
        false
    }
    /// Leaving gives the game up (`quit`), rather than handing the seat to
    /// the friend's buddy.
    fn gives_up(&self) -> bool {
        self.slow()
    }
    /// The seats the game is waiting on. Empty only when it is over or waits
    /// on its own clock (`next_due`).
    fn turn(&self) -> Vec<usize>;
    /// Make a move. `false`, with nothing changed, if `seat` may not.
    fn play(&mut self, seat: usize, m: Self::Move, now: u64, dice: &mut Dice) -> bool;
    /// Only what `seat` may know. `None`: someone looking on.
    fn view(&self, seat: Option<usize>) -> Self::View;
    /// `Some` once it is over: the winning seats, empty for a draw.
    fn winners(&self) -> Option<Vec<usize>>;
    /// Once it is over: the seats (of `seats`) in the order they came in, tied
    /// ones together. A pot of four or more also pays the second place, so a game
    /// that may be played for one writes its own. A pot room takes out of this
    /// whoever left or stopped playing.
    fn places(&self, seats: usize) -> Vec<Vec<usize>> {
        let first = self.winners().unwrap_or_default();
        let rest = (0..seats).filter(|s| !first.contains(s)).collect();
        [first, rest].into_iter().filter(|g: &Vec<usize>| !g.is_empty()).collect()
    }
    /// Does the finished game count? `false` for one cut short (a resignation
    /// or a leave) before the game's own point: no prizes, no report.
    fn counts(&self) -> bool {
        true
    }
    /// Asked once the game is over and counts: the one thing to tell the
    /// others about it.
    fn moment(&self) -> Option<Told> {
        None
    }
    /// A move for a buddy in `seat`, which is in `turn()`. It may only look at
    /// what `view(Some(seat))` shows, and the move must be one `play` takes.
    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Self::Move;
    /// `seat` gives up (`gives_up` games only): the game must end, or never
    /// wait on that seat again.
    fn quit(&mut self, _seat: usize) {}
    /// A friend's turn ran out. Make the game's gentle default move, or
    /// `false` to have a buddy move for them.
    fn timed_out(&mut self, _seat: usize, _now: u64, _dice: &mut Dice) -> bool {
        false
    }
    /// The next time the game does something by itself.
    fn next_due(&self) -> Option<u64> {
        None
    }
    /// It is `now`, at or past `next_due`.
    fn tick(&mut self, _now: u64, _dice: &mut Dice) {}
    /// The room's clocks stood still for `ms` (a pot table with nobody there):
    /// a game with a clock of its own moves it on by that much.
    fn stood(&mut self, _ms: u64) {}
}

/// `Rules` without the type, so one room type holds any game.
pub trait Board: Send {
    fn slow(&self) -> bool;
    fn gives_up(&self) -> bool;
    fn turn(&self) -> Vec<usize>;
    fn play(&mut self, seat: usize, m: &Value, now: u64, dice: &mut Dice) -> bool;
    fn view(&self, seat: Option<usize>) -> Value;
    fn winners(&self) -> Option<Vec<usize>>;
    fn places(&self, seats: usize) -> Vec<Vec<usize>>;
    fn counts(&self) -> bool;
    fn moment(&self) -> Option<Told>;
    fn bot_move(&mut self, seat: usize, style: BotStyle, now: u64, dice: &mut Dice) -> bool;
    fn quit(&mut self, seat: usize);
    fn timed_out(&mut self, seat: usize, now: u64, dice: &mut Dice) -> bool;
    fn next_due(&self) -> Option<u64>;
    fn tick(&mut self, now: u64, dice: &mut Dice);
    fn stood(&mut self, ms: u64);
    fn save(&self) -> Value;
}

impl<R: Rules> Board for R {
    fn slow(&self) -> bool {
        Rules::slow(self)
    }
    fn gives_up(&self) -> bool {
        Rules::gives_up(self)
    }
    fn turn(&self) -> Vec<usize> {
        Rules::turn(self)
    }
    fn play(&mut self, seat: usize, m: &Value, now: u64, dice: &mut Dice) -> bool {
        R::Move::deserialize(m).is_ok_and(|m| Rules::play(self, seat, m, now, dice))
    }
    fn view(&self, seat: Option<usize>) -> Value {
        serde_json::to_value(Rules::view(self, seat)).unwrap_or_default()
    }
    fn winners(&self) -> Option<Vec<usize>> {
        Rules::winners(self)
    }
    fn places(&self, seats: usize) -> Vec<Vec<usize>> {
        Rules::places(self, seats)
    }
    fn counts(&self) -> bool {
        Rules::counts(self)
    }
    fn moment(&self) -> Option<Told> {
        Rules::moment(self)
    }
    fn bot_move(&mut self, seat: usize, style: BotStyle, now: u64, dice: &mut Dice) -> bool {
        let m = self.bot(seat, style, dice);
        Rules::play(self, seat, m, now, dice)
    }
    fn quit(&mut self, seat: usize) {
        Rules::quit(self, seat)
    }
    fn timed_out(&mut self, seat: usize, now: u64, dice: &mut Dice) -> bool {
        Rules::timed_out(self, seat, now, dice)
    }
    fn next_due(&self) -> Option<u64> {
        Rules::next_due(self)
    }
    fn tick(&mut self, now: u64, dice: &mut Dice) {
        Rules::tick(self, now, dice)
    }
    fn stood(&mut self, ms: u64) {
        Rules::stood(self, ms)
    }
    fn save(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// One game, as a room knows it.
pub struct GameKind {
    pub game: NightGame,
    pub name: &'static str,
    pub min: usize,
    pub max: usize,
    pub solo_buddies: usize,
    pub fill: usize,
    pub turn_secs: Option<u32>,
    pub watchable: bool,
    pub pot: Pot,
    pub pot_turn: u32,
    new: fn(usize, &Value, u64, &mut Dice) -> Box<dyn Board>,
    load: fn(Value) -> Option<Box<dyn Board>>,
}

impl GameKind {
    /// Would these options make it a game over days? Such a one has no turn
    /// limit, so it is never for a pot.
    pub fn by_post(&self, options: &Value) -> bool {
        (self.new)(self.min, options, 0, &mut |_| 0).slow()
    }

    pub const fn of<R: Rules>() -> GameKind {
        fn new<R: Rules>(seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Box<dyn Board> {
            Box::new(R::new(seats, options, now, dice))
        }
        fn load<R: Rules>(state: Value) -> Option<Box<dyn Board>> {
            serde_json::from_value::<R>(state).ok().map(|r| Box::new(r) as Box<dyn Board>)
        }
        GameKind {
            game: R::GAME,
            name: R::NAME,
            min: R::MIN_SEATS,
            max: R::MAX_SEATS,
            solo_buddies: R::SOLO_BUDDIES,
            fill: R::FILL_SEATS,
            turn_secs: R::TURN_SECS,
            watchable: R::WATCHABLE,
            pot: R::POT,
            pot_turn: R::POT_TURN,
            new: new::<R>,
            load: load::<R>,
        }
    }
}

/// Someone in a seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// The friend's key on the site. A buddy's seat carries its friend's.
    pub key: String,
    /// `Some`: the buddy plays this seat.
    pub buddy: Option<BotStyle>,
    /// The friend isn't there just now: turns are short.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
    /// The app's number for the buy-in of this seat at a pot table; 0 at a
    /// table for fun.
    #[serde(default, skip_serializing_if = "no_ticket")]
    pub ticket: u64,
    /// Left a pot game, or stopped playing it: the seat is played on, and can
    /// neither win nor be placed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub out: bool,
    /// Turns run out in a row, at a pot table.
    #[serde(default, skip_serializing_if = "none_missed")]
    pub missed: u8,
}

fn no_ticket(ticket: &u64) -> bool {
    *ticket == 0
}

fn none_missed(missed: &u8) -> bool {
    *missed == 0
}

impl Seat {
    pub fn friend(key: &str) -> Seat {
        Seat { key: key.to_owned(), buddy: None, away: false, ticket: 0, out: false, missed: 0 }
    }

    /// A friend playing for themself.
    pub fn is(&self, key: &str) -> bool {
        self.buddy.is_none() && self.key == key
    }
}

impl Saved {
    /// What the host picked when opening.
    pub fn options(&self) -> &Value {
        &self.options
    }
}

pub struct Room {
    pub id: u64,
    kind: &'static GameKind,
    seats: Vec<Seat>,
    /// Who may sit; empty for any friend.
    invited: Vec<String>,
    options: Value,
    board: Option<Box<dyn Board>>,
    /// The friends it began with.
    players: Vec<String>,
    started: u64,
    ended: Option<u64>,
    /// When the seats now waited on began to be.
    since: u64,
    /// The last thing anybody did.
    touched: u64,
    report: Option<Finished>,
    /// What each seat paid; `None` at a table for fun.
    stake: Option<Shells>,
    /// The pot is written down: only then is the result told.
    settled: bool,
    /// A pot game that ended because only this seat was left in.
    last_in: Option<usize>,
    /// The friends are back: the next tick starts the clocks again.
    back: bool,
    /// When a friend still in a pot game was last there. `None`: loaded, and
    /// not looked at since (`resume`). Not written down.
    heard: Option<u64>,
    /// As written down (`Saved::stood_since`), until `resume` takes it.
    stood_since: Option<u64>,
}

/// A room as it is written down.
#[derive(Serialize, Deserialize)]
pub struct Saved {
    id: u64,
    game: NightGame,
    seats: Vec<Seat>,
    #[serde(default)]
    invited: Vec<String>,
    #[serde(default)]
    options: Value,
    state: Option<Value>,
    players: Vec<String>,
    started: u64,
    ended: Option<u64>,
    since: u64,
    touched: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stake: Option<Shells>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    settled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_in: Option<usize>,
    /// Since when the clocks stood, if they did at the time of writing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stood_since: Option<u64>,
}

impl Room {
    /// A new room for fun with `host` in the first seat.
    pub fn open(id: u64, kind: &'static GameKind, host: &str, invited: Vec<String>, options: Value, now: u64) -> Room {
        Room {
            id,
            kind,
            seats: vec![Seat::friend(host)],
            invited,
            options,
            board: None,
            players: Vec::new(),
            started: 0,
            ended: None,
            since: now,
            touched: now,
            report: None,
            stake: None,
            settled: false,
            last_in: None,
            back: false,
            heard: Some(now),
            stood_since: None,
        }
    }

    /// `open`, or for the pot with the host's own buy-in. `None`: the game
    /// isn't played that way, or that is no buy-in.
    pub fn open_with(id: u64, kind: &'static GameKind, host: &str, invited: Vec<String>, options: Value, buy: Option<Buy>, now: u64) -> Option<Room> {
        let fine = match buy {
            None => kind.pot != Pot::Only,
            Some(buy) => kind.pot != Pot::Never && buy.allowed() && !kind.by_post(&options),
        };
        let mut room = fine.then(|| Room::open(id, kind, host, invited, options, now))?;
        if let Some(buy) = buy {
            room.stake = Some(buy.stake);
            room.seats[0].ticket = buy.ticket;
        }
        Some(room)
    }

    pub fn kind(&self) -> &'static GameKind {
        self.kind
    }

    pub fn seats(&self) -> &[Seat] {
        &self.seats
    }

    /// What each seat paid; `None` at a table for fun.
    pub fn stake(&self) -> Option<Shells> {
        self.stake
    }

    /// The pot is written down (`paid`).
    pub fn settled(&self) -> bool {
        self.settled
    }

    /// The seat `key` plays. Not one that is out of a pot game.
    pub fn seat_of(&self, key: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.is(key))
    }

    /// The friend who may start it: the first one sitting.
    pub fn host(&self) -> Option<&str> {
        self.seats.iter().find(|s| s.buddy.is_none()).map(|s| s.key.as_str())
    }

    pub fn started(&self) -> bool {
        self.board.is_some()
    }

    pub fn over(&self) -> bool {
        self.ended.is_some()
    }

    pub fn touched(&self) -> u64 {
        self.touched
    }

    /// Nobody is left who could play: the room can go.
    pub fn empty(&self) -> bool {
        self.host().is_none()
    }

    /// Played over days (known once it has begun).
    pub fn slow(&self) -> bool {
        self.board.as_ref().is_some_and(|b| b.slow())
    }

    /// May `key` sit, or is this invitation for someone else?
    pub fn asks(&self, key: &str) -> bool {
        self.invited.is_empty() || self.invited.iter().any(|k| k == key)
    }

    /// Take a free seat before the start, at a table for fun.
    pub fn sit(&mut self, key: &str, now: u64) -> bool {
        self.sit_with(key, None, now)
    }

    /// `sit`, or with the buy-in of a pot table, which must be its stake.
    pub fn sit_with(&mut self, key: &str, buy: Option<Buy>, now: u64) -> bool {
        let fits = match (self.stake, buy) {
            (None, None) => true,
            (Some(stake), Some(buy)) => buy.stake == stake && buy.allowed() && self.seats.iter().all(|s| s.ticket != buy.ticket),
            _ => false,
        };
        let max = if self.stake.is_some() { self.kind.max.min(pot::MOST_SEATS) } else { self.kind.max };
        if !fits || self.board.is_some() || self.seat_of(key).is_some() || self.seats.len() >= max || !self.asks(key) {
            return false;
        }
        self.seats.push(Seat { ticket: buy.map_or(0, |b| b.ticket), ..Seat::friend(key) });
        self.touched = now;
        true
    }

    /// Get up. In a game, the friend's buddy plays on, unless leaving gives
    /// the game up. Leaving a pot game before its end gives up the buy-in.
    pub fn leave(&mut self, key: &str, style: BotStyle, now: u64) -> bool {
        let Some(at) = self.seat_of(key) else { return false };
        self.touched = now;
        match &mut self.board {
            None => {
                self.seats.remove(at);
            }
            Some(_) if self.stake.is_some() => {
                if self.ended.is_none() {
                    self.put_out(at);
                    self.settle(now);
                } else {
                    // Played out: getting up changes nothing of the result.
                    self.seats[at].buddy = Some(PLAIN);
                }
            }
            Some(board) => {
                if board.gives_up() && self.ended.is_none() {
                    board.quit(at);
                }
                self.seats[at].buddy = Some(style);
                self.settle(now);
            }
        }
        true
    }

    /// Before a pot game starts: whoever was not heard from for `ms` gets up,
    /// and has the buy-in back. `true` if somebody did.
    pub fn drop_absent(&mut self, now: u64, ms: u64, heard: impl Fn(&str) -> Option<u64>) -> bool {
        if self.stake.is_none() || self.board.is_some() {
            return false;
        }
        let (had, touched) = (self.seats.len(), self.touched);
        self.seats.retain(|s| now < heard(&s.key).unwrap_or(0).max(touched) + ms);
        self.seats.len() != had
    }

    fn put_out(&mut self, at: usize) {
        let seat = &mut self.seats[at];
        (seat.buddy, seat.out, seat.away) = (Some(PLAIN), true, false);
    }

    /// The host deals. `buddies` sit in up to that many free seats, and in as
    /// many as the game needs to begin. A pot game is for the friends sitting
    /// only, two at the least.
    pub fn start(&mut self, key: &str, buddies: &[(String, BotStyle)], wanted: usize, now: u64, dice: &mut Dice) -> bool {
        if self.board.is_some() || self.host() != Some(key) {
            return false;
        }
        let friends = self.seats.len();
        // Nobody's buy-in is played for while they are elsewhere.
        if self.stake.is_some() && (!(self.kind.min.max(2)..=pot::MOST_SEATS).contains(&friends) || self.seats.iter().any(|s| s.away)) {
            return false;
        }
        let seats = match self.kind.fill {
            _ if self.stake.is_some() => friends,
            0 => friends,
            fill => (friends + wanted).min(fill).clamp(self.kind.min, self.kind.max).max(friends),
        };
        let mut free: Vec<&(String, BotStyle)> = buddies.iter().filter(|(k, _)| self.seat_of(k).is_none()).collect();
        let mut filled = Vec::new();
        while friends + filled.len() < seats && !free.is_empty() {
            let (key, style) = free.remove(dice(free.len() as u32) as usize % free.len().max(1));
            filled.push(Seat { buddy: Some(*style), ..Seat::friend(key) });
        }
        if friends + filled.len() < self.kind.min {
            return false;
        }
        self.players = self.seats.iter().map(|s| s.key.clone()).collect();
        self.seats.extend(filled);
        // The rules are told of a stake: a game for shells cannot turn slow.
        let mut options = self.options.clone();
        if self.stake.is_some() {
            if !options.is_object() {
                options = Value::Object(Default::default());
            }
            options["pot"] = true.into();
        }
        self.board = Some((self.kind.new)(self.seats.len(), &options, now, dice));
        (self.started, self.since, self.touched) = (now, now, now);
        self.heard = Some(now);
        true
    }

    /// `key`'s friend moves.
    pub fn play(&mut self, key: &str, m: &Value, now: u64, dice: &mut Dice) -> bool {
        let Some(seat) = self.seat_of(key) else { return false };
        // A move may be the first thing since the friends came back.
        self.go_on(now);
        let Some(board) = &mut self.board else { return false };
        if self.ended.is_some() {
            return false;
        }
        let waiting = board.turn();
        if !board.play(seat, m, now, dice) {
            return false;
        }
        self.touched = now;
        // At Igloo 21 all pick at once: the wait starts over with a new beat only,
        // which the last pick brings (one seat may pick beat after beat).
        let new_wait = if self.kind.game == NightGame::Igloo21 { waiting.len() == 1 } else { board.turn() != waiting };
        if new_wait {
            self.since = now;
        }
        self.seats[seat].missed = 0;
        self.settle(now);
        true
    }

    /// Say which friends are here. `true` if that changed a seat.
    pub fn presence(&mut self, here: impl Fn(&str) -> bool) -> bool {
        let stopped = self.stopped();
        let mut changed = false;
        for seat in self.seats.iter_mut().filter(|s| s.buddy.is_none()) {
            let away = !here(&seat.key);
            changed |= seat.away != away;
            seat.away = away;
        }
        self.back |= stopped && !self.stopped();
        changed
    }

    /// A pot game's clocks stand still while no friend still in it is there.
    fn stopped(&self) -> bool {
        self.stake.is_some() && self.board.is_some() && self.ended.is_none() && !self.anyone_there()
    }

    fn anyone_there(&self) -> bool {
        self.seats.iter().any(|s| s.buddy.is_none() && !s.away)
    }

    /// A pot room read back from disk: a restart costs nobody a turn.
    pub fn resume(&mut self, now: u64) {
        if self.stake.is_some() && self.heard.is_none() {
            // With nobody there when written down, the clocks stood from then.
            // Else the turn under way begins again.
            let from = self.stood_since.take().unwrap_or(self.since);
            self.restart(from, now);
            (self.touched, self.heard) = (now, Some(now));
        }
    }

    /// Since when clocks that are stopped have stood: when a friend was last
    /// there, and never before the turn under way began.
    fn last_running(&self) -> u64 {
        self.heard.map_or(self.since, |t| t.max(self.since))
    }

    /// The friends are back: start the clocks again, before anything is judged
    /// by them.
    fn go_on(&mut self, now: u64) {
        if !self.stopped() && std::mem::take(&mut self.back) {
            self.restart(self.last_running(), now);
        }
    }

    /// The clocks have stood from `from` to `now`: the wait starts over, and a
    /// game with its own clock is told.
    fn restart(&mut self, from: u64, now: u64) {
        self.since = now;
        if let Some(board) = &mut self.board {
            board.stood(now.saturating_sub(from));
        }
    }

    /// Note that a friend still in is there just now (after `presence`).
    pub fn hear(&mut self, now: u64) {
        if self.anyone_there() {
            self.heard = Some(now);
        }
    }

    /// A pot game under way that nobody still in has been at for `ms`.
    pub fn abandoned(&self, now: u64, ms: u64) -> bool {
        self.stake.is_some() && self.board.is_some() && self.ended.is_none() && self.heard.is_some_and(|t| now >= t + ms)
    }

    /// When `seat`, waited on since `self.since`, is moved for.
    fn moves_at(&self, seat: usize) -> Option<(u64, BotStyle)> {
        let at = self.seats.get(seat)?;
        // A friend's own buddy is not known here: it plays plainly.
        match at.buddy {
            Some(style) => Some((self.since + BOT_MS, style)),
            // At a pot table the whole turn is theirs, there or not.
            None if self.stake.is_some() => Some((self.since + u64::from(self.kind.turn_secs.unwrap_or(self.kind.pot_turn)) * 1000, PLAIN)),
            None if self.slow() => None,
            None => {
                let limit = self.turn_limit();
                let full = limit.map(|s| self.since + u64::from(s) * 1000);
                let short = (at.away && limit.is_some()).then_some(self.since + AWAY_MS);
                full.into_iter().chain(short).min().map(|t| (t, PLAIN))
            }
        }
    }

    /// A turn's time here, if anyone is kept waiting by a slow one.
    fn turn_limit(&self) -> Option<u32> {
        self.kind.turn_secs.filter(|_| self.seats.iter().filter(|s| s.buddy.is_none()).count() > 1)
    }

    /// The next time anything happens by itself.
    pub fn next_due(&self) -> Option<u64> {
        let board = self.board.as_ref().filter(|_| self.ended.is_none() && !self.stopped())?;
        board.turn().into_iter().filter_map(|s| self.moves_at(s).map(|m| m.0)).chain(board.next_due()).min()
    }

    /// Do one thing that is due by `now`; `true` if something happened. Buddies
    /// move one at a time, so that each move is seen.
    pub fn tick(&mut self, now: u64, dice: &mut Dice) -> bool {
        if self.ended.is_some() || self.stopped() {
            return false;
        }
        self.go_on(now);
        let Some(board) = &self.board else { return false };
        let waiting = board.turn();
        let due = waiting.iter().filter_map(|&s| self.moves_at(s).map(|(t, style)| (t, s, style))).filter(|m| m.0 <= now).min_by_key(|m| m.0);
        let own = board.next_due().is_some_and(|t| t <= now);
        let mut ran_out = None;
        let Some(board) = &mut self.board else { return false };
        if own {
            board.tick(now, dice);
        } else if let Some((_, seat, style)) = due {
            let friend = self.seats[seat].buddy.is_none();
            if !(friend && board.timed_out(seat, now, dice)) && !board.bot_move(seat, style, now, dice) {
                // A buddy with a move the rules refuse: wait, don't spin.
                self.since = now;
                return false;
            }
            ran_out = Some(seat).filter(|&s| self.stake.is_some() && self.seats[s].buddy.is_none());
        } else {
            return false;
        }
        // Each move gets its own wait, also when the turn stays. Not within a beat
        // of Igloo 21: one who keeps the others waiting gets no more time for it.
        let new_wait = if self.kind.game == NightGame::Igloo21 && !own { waiting.len() == 1 } else { board.turn() != waiting || due.is_some() };
        if new_wait {
            self.since = now;
        }
        if let Some(seat) = ran_out {
            self.seats[seat].missed = self.seats[seat].missed.saturating_add(1);
            if self.seats[seat].missed >= MOST_MISSED {
                self.put_out(seat);
            }
        }
        self.settle(now);
        true
    }

    /// Note the end, once. A pot game's report waits for `paid`.
    fn settle(&mut self, now: u64) {
        if self.ended.is_some() {
            return;
        }
        if self.stake.is_some() {
            let mut still_in = (0..self.seats.len()).filter(|&s| !self.seats[s].out);
            if let (Some(seat), None) = (still_in.next(), still_in.next()) {
                (self.last_in, self.ended, self.touched) = (Some(seat), Some(now), now);
                return;
            }
        }
        if self.board.as_ref().and_then(|b| b.winners()).is_none() {
            return;
        }
        // It is kept from its end on, also one that ran out by itself.
        (self.ended, self.touched) = (Some(now), now);
        if self.stake.is_none() {
            self.report = self.reported(now);
        }
    }

    /// What Game Night hears of the game, which ended at `ended`.
    fn reported(&self, ended: u64) -> Option<Finished> {
        let board = self.board.as_ref()?;
        let pot = self.stake.is_some();
        // A game with one friend is practice. Igloo 21 for the pot is no night's game.
        if self.players.len() < 2 || (pot && self.kind.game == NightGame::Igloo21) || (self.last_in.is_none() && !board.counts()) {
            return None;
        }
        // A seat a friend began in is theirs to win, even if their buddy
        // finished it; a buddy's own seat wins for nobody.
        let friend = |s: usize| self.seats.get(s).filter(|s| self.players.contains(&s.key)).map(|s| s.key.clone());
        let winners = self.winners().into_iter().filter_map(friend).collect();
        // Nothing is said about a buddy's own seat.
        let told = if self.last_in.is_some() { None } else { board.moment() };
        let moment = told.and_then(|t| Some(Moment { word: t.word.to_owned(), about: friend(t.about)?, by: t.by.and_then(friend), n: t.n }));
        Some(Finished { game: self.kind.game, started: self.started / 1000, ended: ended / 1000, players: self.players.clone(), winners, moment, pot })
    }

    /// A finished pot game's seats still in, in the order they came in: the
    /// game's `places` without those out, and nobody missing or twice.
    fn places(&self) -> Vec<Vec<usize>> {
        if let Some(seat) = self.last_in {
            return vec![vec![seat]];
        }
        let mut left: Vec<usize> = (0..self.seats.len()).filter(|&s| !self.seats[s].out).collect();
        let given = self.board.as_ref().map(|b| b.places(self.seats.len())).unwrap_or_default();
        let mut places = Vec::new();
        for mut group in given {
            group.retain(|seat| left.iter().position(|s| s == seat).map(|at| left.remove(at)).is_some());
            if !group.is_empty() {
                places.push(group);
            }
        }
        if !left.is_empty() {
            places.push(left);
        }
        places
    }

    fn winners(&self) -> Vec<usize> {
        let of_board = self.board.as_ref().and_then(|b| b.winners());
        if self.stake.is_none() {
            return of_board.unwrap_or_default();
        }
        if self.ended.is_none() {
            return Vec::new();
        }
        let first = self.places().into_iter().next().unwrap_or_default();
        // A draw of everyone still in is still nobody's win.
        let draw = self.last_in.is_none() && of_board.is_some_and(|w| w.is_empty()) && first.len() == self.seats.iter().filter(|s| !s.out).count();
        if draw {
            Vec::new()
        } else {
            first
        }
    }

    /// What a pot game that is over came to, by the friend's key: one due for
    /// everyone who paid, and no shell more or less than they put in. `at`:
    /// seconds since 1970.
    pub fn dues(&self, at: u64) -> Vec<(String, Due)> {
        let Some(stake) = self.stake.filter(|_| self.ended.is_some()) else { return Vec::new() };
        let paid = self.seats.len();
        let pays = pot::pays(stake, paid, &self.places());
        let due = |(i, seat): (usize, &Seat)| {
            let lost = if pays.is_empty() { (1, stake) } else { (paid as u8, 0) };
            let (place, pay) = pays.iter().find(|p| p.0 == i).map_or(lost, |p| (p.1, p.2));
            (seat.key.clone(), Due { ticket: seat.ticket, game: self.kind.game, room: self.id, stake, pay, place, of: paid as u8, at })
        };
        self.seats.iter().enumerate().map(due).collect()
    }

    /// The pot is on disk: the result may be told, and the report is made.
    pub fn paid(&mut self, now: u64) {
        let Some(ended) = self.ended.filter(|_| self.stake.is_some() && !self.settled) else { return };
        (self.settled, self.touched) = (true, now);
        self.report = self.reported(ended);
    }

    /// The PC `from` signed in as `to`: its seat at a pot table is the
    /// account's, unless the account sits here already. `true` if anything
    /// changed.
    pub fn takeover(&mut self, from: &str, to: &str) -> bool {
        if self.stake.is_none() || self.seats.iter().any(|s| s.key == to) {
            return false;
        }
        let mut had = false;
        for key in self.seats.iter_mut().map(|s| &mut s.key).chain(&mut self.players).chain(&mut self.invited) {
            if key == from {
                to.clone_into(key);
                had = true;
            }
        }
        had
    }

    /// Once a game that counts is over: did `key` win it?
    pub fn won(&self, key: &str) -> Option<bool> {
        let board = self.board.as_ref().filter(|b| self.ended.is_some() && b.counts())?;
        Some(board.winners()?.contains(&self.seat_of(key)?))
    }

    /// The report of a game that just ended, once.
    pub fn take_finished(&mut self) -> Option<Finished> {
        self.report.take()
    }

    /// What `key` is shown of this room.
    pub fn shown(&self, key: &str, now: u64) -> RoomView {
        let your = self.seat_of(key);
        let board = self.board.as_ref();
        let turn = board.filter(|_| self.ended.is_none()).map(|b| b.turn()).unwrap_or_default();
        let settling = self.stake.is_some() && self.ended.is_some() && !self.settled;
        let left = your.filter(|s| turn.contains(s) && !self.stopped()).and_then(|s| self.moves_at(s)).map(|(t, _)| t.saturating_sub(now));
        RoomView {
            id: self.id,
            game: self.kind.game,
            seats: self.seats.iter().map(|s| SeatView { key: s.key.clone(), buddy: s.buddy.is_some(), away: s.away }).collect(),
            host: self.host().map(str::to_owned),
            your,
            started: self.board.is_some(),
            over: self.ended.is_some() && !settling,
            stake: self.stake,
            settling,
            // Nobody is told how it came out before the pot is written down.
            winners: if settling { Vec::new() } else { self.winners() },
            turn,
            left_ms: left,
            invited: self.invited.clone(),
            slow: self.slow() && self.stake.is_none(),
            view: board.filter(|_| your.is_some() || self.kind.watchable).map(|b| b.view(your)),
        }
    }

    pub fn save(&self) -> Saved {
        Saved {
            id: self.id,
            game: self.kind.game,
            seats: self.seats.clone(),
            invited: self.invited.clone(),
            options: self.options.clone(),
            state: self.board.as_ref().map(|b| b.save()),
            players: self.players.clone(),
            started: self.started,
            ended: self.ended,
            since: self.since,
            touched: self.touched,
            stake: self.stake,
            settled: self.settled,
            last_in: self.last_in,
            stood_since: match self.heard {
                None => self.stood_since,
                Some(_) => self.stopped().then(|| self.last_running()),
            },
        }
    }

    /// `None`: a game this build doesn't have, or a state it can't read.
    pub fn load(saved: Saved, kinds: impl Fn(NightGame) -> Option<&'static GameKind>) -> Option<Room> {
        let kind = kinds(saved.game)?;
        let board = match saved.state {
            Some(state) => Some((kind.load)(state)?),
            None => None,
        };
        let Saved { id, seats, invited, options, players, started, ended, since, touched, stake, settled, last_in, stood_since, .. } = saved;
        Some(Room { id, kind, seats, invited, options, board, players, started, ended, since, touched, report: None, stake, settled, last_in, back: false, heard: None, stood_since })
    }
}

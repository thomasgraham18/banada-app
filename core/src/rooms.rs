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
};

mod games;
#[cfg(test)]
mod tests;
mod wire;

pub use games::{kind, KINDS};
pub use wire::*;

/// A buddy thinks this long before it moves.
pub const BOT_MS: u64 = 1200;
/// An away friend's turn, moved for them.
pub const AWAY_MS: u64 = 1500;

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
}

/// `Rules` without the type, so one room type holds any game.
pub trait Board: Send {
    fn slow(&self) -> bool;
    fn gives_up(&self) -> bool;
    fn turn(&self) -> Vec<usize>;
    fn play(&mut self, seat: usize, m: &Value, now: u64, dice: &mut Dice) -> bool;
    fn view(&self, seat: Option<usize>) -> Value;
    fn winners(&self) -> Option<Vec<usize>>;
    fn counts(&self) -> bool;
    fn moment(&self) -> Option<Told>;
    fn bot_move(&mut self, seat: usize, style: BotStyle, now: u64, dice: &mut Dice) -> bool;
    fn quit(&mut self, seat: usize);
    fn timed_out(&mut self, seat: usize, now: u64, dice: &mut Dice) -> bool;
    fn next_due(&self) -> Option<u64>;
    fn tick(&mut self, now: u64, dice: &mut Dice);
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
    new: fn(usize, &Value, u64, &mut Dice) -> Box<dyn Board>,
    load: fn(Value) -> Option<Box<dyn Board>>,
}

impl GameKind {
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
}

impl Seat {
    pub fn friend(key: &str) -> Seat {
        Seat { key: key.to_owned(), buddy: None, away: false }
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
}

impl Room {
    /// A new room with `host` in the first seat.
    pub fn open(id: u64, kind: &'static GameKind, host: &str, invited: Vec<String>, options: Value, now: u64) -> Room {
        Room { id, kind, seats: vec![Seat::friend(host)], invited, options, board: None, players: Vec::new(), started: 0, ended: None, since: now, touched: now, report: None }
    }

    pub fn kind(&self) -> &'static GameKind {
        self.kind
    }

    pub fn seats(&self) -> &[Seat] {
        &self.seats
    }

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

    /// Take a free seat before the start.
    pub fn sit(&mut self, key: &str, now: u64) -> bool {
        if self.board.is_some() || self.seat_of(key).is_some() || self.seats.len() >= self.kind.max || !self.asks(key) {
            return false;
        }
        self.seats.push(Seat::friend(key));
        self.touched = now;
        true
    }

    /// Get up. In a game, the friend's buddy plays on, unless leaving gives
    /// the game up.
    pub fn leave(&mut self, key: &str, style: BotStyle, now: u64) -> bool {
        let Some(at) = self.seat_of(key) else { return false };
        self.touched = now;
        match &mut self.board {
            None => {
                self.seats.remove(at);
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

    /// The host deals. `buddies` sit in up to that many free seats, and in as
    /// many as the game needs to begin.
    pub fn start(&mut self, key: &str, buddies: &[(String, BotStyle)], wanted: usize, now: u64, dice: &mut Dice) -> bool {
        if self.board.is_some() || self.host() != Some(key) {
            return false;
        }
        let friends = self.seats.len();
        let seats = match self.kind.fill {
            0 => friends,
            fill => (friends + wanted).min(fill).clamp(self.kind.min, self.kind.max).max(friends),
        };
        let mut free: Vec<&(String, BotStyle)> = buddies.iter().filter(|(k, _)| self.seat_of(k).is_none()).collect();
        let mut filled = Vec::new();
        while friends + filled.len() < seats && !free.is_empty() {
            let (key, style) = free.remove(dice(free.len() as u32) as usize % free.len().max(1));
            filled.push(Seat { key: key.clone(), buddy: Some(*style), away: false });
        }
        if friends + filled.len() < self.kind.min {
            return false;
        }
        self.players = self.seats.iter().map(|s| s.key.clone()).collect();
        self.seats.extend(filled);
        self.board = Some((self.kind.new)(self.seats.len(), &self.options, now, dice));
        (self.started, self.since, self.touched) = (now, now, now);
        true
    }

    /// `key`'s friend moves.
    pub fn play(&mut self, key: &str, m: &Value, now: u64, dice: &mut Dice) -> bool {
        let Some(seat) = self.seat_of(key) else { return false };
        let Some(board) = &mut self.board else { return false };
        if self.ended.is_some() {
            return false;
        }
        let waiting = board.turn();
        if !board.play(seat, m, now, dice) {
            return false;
        }
        self.touched = now;
        if board.turn() != waiting {
            self.since = now;
        }
        self.settle(now);
        true
    }

    /// Say which friends are here. `true` if that changed a seat.
    pub fn presence(&mut self, here: impl Fn(&str) -> bool) -> bool {
        let mut changed = false;
        for seat in self.seats.iter_mut().filter(|s| s.buddy.is_none()) {
            let away = !here(&seat.key);
            changed |= seat.away != away;
            seat.away = away;
        }
        changed
    }

    /// When `seat`, waited on since `self.since`, is moved for.
    fn moves_at(&self, seat: usize) -> Option<(u64, BotStyle)> {
        let at = self.seats.get(seat)?;
        // A friend's own buddy is not known here: it plays plainly.
        let plain = BotStyle { temper: Temper::Sleepy, skill: 1 };
        match at.buddy {
            Some(style) => Some((self.since + BOT_MS, style)),
            None if self.slow() => None,
            None => {
                let limit = self.turn_limit();
                let full = limit.map(|s| self.since + u64::from(s) * 1000);
                let short = (at.away && limit.is_some()).then_some(self.since + AWAY_MS);
                full.into_iter().chain(short).min().map(|t| (t, plain))
            }
        }
    }

    /// A turn's time here, if anyone is kept waiting by a slow one.
    fn turn_limit(&self) -> Option<u32> {
        self.kind.turn_secs.filter(|_| self.seats.iter().filter(|s| s.buddy.is_none()).count() > 1)
    }

    /// The next time anything happens by itself.
    pub fn next_due(&self) -> Option<u64> {
        let board = self.board.as_ref().filter(|_| self.ended.is_none())?;
        board.turn().into_iter().filter_map(|s| self.moves_at(s).map(|m| m.0)).chain(board.next_due()).min()
    }

    /// Do one thing that is due by `now`; `true` if something happened. Buddies
    /// move one at a time, so that each move is seen.
    pub fn tick(&mut self, now: u64, dice: &mut Dice) -> bool {
        if self.ended.is_some() {
            return false;
        }
        let Some(board) = &self.board else { return false };
        let waiting = board.turn();
        let due = waiting.iter().filter_map(|&s| self.moves_at(s).map(|(t, style)| (t, s, style))).filter(|m| m.0 <= now).min_by_key(|m| m.0);
        let own = board.next_due().is_some_and(|t| t <= now);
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
        } else {
            return false;
        }
        // Each move gets its own wait, also when the turn stays.
        if board.turn() != waiting || due.is_some() {
            self.since = now;
        }
        self.settle(now);
        true
    }

    /// Note the end, once.
    fn settle(&mut self, now: u64) {
        if self.ended.is_some() {
            return;
        }
        let Some(winners) = self.board.as_ref().and_then(|b| b.winners()) else { return };
        self.ended = Some(now);
        // A game with one friend is practice.
        if self.players.len() < 2 || !self.board.as_ref().is_some_and(|b| b.counts()) {
            return;
        }
        // A seat a friend began in is theirs to win, even if their buddy
        // finished it; a buddy's own seat wins for nobody.
        let friend = |s: usize| self.seats.get(s).filter(|s| self.players.contains(&s.key)).map(|s| s.key.clone());
        let winners = winners.into_iter().filter_map(friend).collect();
        // Nothing is said about a buddy's own seat.
        let told = self.board.as_ref().and_then(|b| b.moment());
        let moment = told.and_then(|t| Some(Moment { word: t.word.to_owned(), about: friend(t.about)?, by: t.by.and_then(friend), n: t.n }));
        self.report = Some(Finished { game: self.kind.game, started: self.started / 1000, ended: now / 1000, players: self.players.clone(), winners, moment });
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
        let left = your.filter(|s| turn.contains(s)).and_then(|s| self.moves_at(s)).map(|(t, _)| t.saturating_sub(now));
        RoomView {
            id: self.id,
            game: self.kind.game,
            seats: self.seats.iter().map(|s| SeatView { key: s.key.clone(), buddy: s.buddy.is_some(), away: s.away }).collect(),
            host: self.host().map(str::to_owned),
            your,
            started: self.board.is_some(),
            over: self.ended.is_some(),
            winners: board.and_then(|b| b.winners()).unwrap_or_default(),
            turn,
            left_ms: left,
            invited: self.invited.clone(),
            slow: self.slow(),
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
        }
    }

    /// `None`: a game this build doesn't have, or a state it can't read.
    pub fn load(saved: Saved, kinds: impl Fn(NightGame) -> Option<&'static GameKind>) -> Option<Room> {
        let kind = kinds(saved.game)?;
        let board = match saved.state {
            Some(state) => Some((kind.load)(state)?),
            None => None,
        };
        let Saved { id, seats, invited, options, players, started, ended, since, touched, .. } = saved;
        Some(Room { id, kind, seats, invited, options, board, players, started, ended, since, touched, report: None })
    }
}

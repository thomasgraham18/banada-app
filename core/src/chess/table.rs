//! Chess at the friends' table: seats 0 and 1, the clocks, resigning and draw
//! offers, over `crate::rooms`.

use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{takes_draw, think, Draw, End, Game, How, Move, Side, Square, Style, WALRUS_LEVEL};
use crate::{
    gamenight_result::NightGame,
    pot::Pot,
    rooms::{BotStyle, Dice, Rules, Told},
};

/// A game cut short counts from this many half-moves: 10 moves each.
const COUNTS_FROM: usize = 20;
const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;
/// A checkmate this early (the loser's moves) is worth telling.
const QUICK_MATE: usize = 10;
/// Mr. Walrus's node cap at the table: the engine runs on the app's UI thread,
/// so he stays under about 0.7 s in a release build.
const WALRUS_NODES: u64 = 220_000;
/// A debug build's engine is some ten times slower: keep the window awake.
const DEBUG_NODES: u64 = 15_000;
/// Against a buddy on this PC: how often the player may take a move back,
pub const TAKE_BACKS: u8 = 3;
/// and ask what the buddy would do.
pub const HINTS: u8 = 3;
/// The hint's node cap: it is thought on the UI thread.
const HINT_NODES: u64 = 30_000;

/// How hard the buddies at the table try. The host picks it:
/// `{"strength": "hard"}`. It never touches a friend's own moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    /// One step younger than the buddy is.
    Easy,
    /// As old as it is.
    #[default]
    Own,
    /// One step older.
    Hard,
    /// Mr. Walrus sits in for it.
    Walrus,
}

impl Strength {
    /// The engine's style for a buddy's seat.
    pub fn style(self, buddy: BotStyle) -> Style {
        let skill = buddy.skill.min(3);
        let level = match self {
            Strength::Easy => skill.saturating_sub(1),
            Strength::Own => skill,
            Strength::Hard => (skill + 1).min(3),
            Strength::Walrus => return Style { level: WALRUS_LEVEL, temper: None, nodes: Some(WALRUS_NODES) },
        };
        Style::new(level, Some(buddy.temper))
    }
}

/// How fast the game is played. The host picks it: `{"pace": "day3"}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    /// 5 minutes and 3 seconds a move.
    Quick,
    /// 10 minutes and 5 seconds a move.
    #[default]
    Standard,
    /// 30 minutes.
    Long,
    /// By post: so long for each move.
    Day1,
    Day3,
    Day7,
}

impl Pace {
    pub fn by_post(self) -> bool {
        matches!(self, Pace::Day1 | Pace::Day3 | Pace::Day7)
    }
    /// (time at the start or for each move by post, added after a move).
    pub fn clock(self) -> (u64, u64) {
        match self {
            Pace::Quick => (5 * MINUTE, 3000),
            Pace::Standard => (10 * MINUTE, 5000),
            Pace::Long => (30 * MINUTE, 0),
            Pace::Day1 => (DAY, 0),
            Pace::Day3 => (3 * DAY, 0),
            Pace::Day7 => (7 * DAY, 0),
        }
    }
}

/// What a seat sends. On the wire: `{"move":"e2e4"}`, `"resign"`,
/// `"offer_draw"`, `"accept_draw"`, `"decline_draw"`, `"offer_later"`,
/// `"accept_later"`, `"decline_later"`, `"take_back"`, `"hint"`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Play {
    Move(Move),
    Resign,
    OfferDraw,
    AcceptDraw,
    DeclineDraw,
    /// Carry on later: offer to turn a live game into one by post.
    OfferLater,
    AcceptLater,
    DeclineLater,
    /// Against a buddy on this PC only, and never against Mr. Walrus.
    TakeBack,
    Hint,
}

/// The same for both seats and for someone looking on: chess hides nothing.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct View {
    /// The seat that plays White.
    pub white: usize,
    pub moves: Vec<Move>,
    pub end: Option<End>,
    pub pace: Pace,
    /// The seat whose draw offer stands.
    pub offer: Option<usize>,
    /// By seat, ms left when the side to move began. By post, a move's time.
    pub left_ms: [u64; 2],
    /// When the side to move runs out, ms since 1970 on the site's clock.
    pub deadline: u64,
    pub counts: bool,
    #[serde(default)]
    pub strength: Strength,
    /// A game against a buddy on this PC: there is no clock.
    #[serde(default)]
    pub untimed: bool,
    /// The seat whose offer to carry on later stands.
    #[serde(default)]
    pub later: Option<usize>,
    /// Played for shells: it cannot become a game by post.
    #[serde(default)]
    pub pot: bool,
    #[serde(default)]
    pub backs_left: u8,
    #[serde(default)]
    pub hints_left: u8,
    /// The piece the buddy points at, until the next move.
    #[serde(default)]
    pub hint: Option<Square>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    pace: Pace,
    white: usize,
    moves: Vec<Move>,
    end: Option<End>,
    offer: Option<usize>,
    /// By seat: how many moves it had made when it last offered a draw.
    offered: [Option<usize>; 2],
    left: [u64; 2],
    since: u64,
    #[serde(default)]
    strength: Strength,
    #[serde(default)]
    untimed: bool,
    #[serde(default)]
    later: Option<usize>,
    /// As `offered`, for carrying on later.
    #[serde(default)]
    offered_later: [Option<usize>; 2],
    #[serde(default)]
    pot: bool,
    #[serde(default)]
    backs: u8,
    #[serde(default)]
    hints: u8,
    #[serde(default)]
    hint: Option<Square>,
}

/// The table's state.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "Saved", into = "Saved")]
pub struct Table {
    game: Game,
    pace: Pace,
    white: usize,
    offer: Option<usize>,
    offered: [Option<usize>; 2],
    left: [u64; 2],
    since: u64,
    strength: Strength,
    untimed: bool,
    later: Option<usize>,
    offered_later: [Option<usize>; 2],
    pot: bool,
    /// Take-backs and hints used.
    backs: u8,
    hints: u8,
    hint: Option<Square>,
}

impl TryFrom<Saved> for Table {
    type Error = &'static str;
    fn try_from(s: Saved) -> Result<Table, &'static str> {
        let mut game = Game::from_moves(&s.moves).ok_or("moves that are not a game")?;
        if s.white > 1 || s.offer.is_some_and(|o| o > 1) || s.later.is_some_and(|o| o > 1) {
            return Err("no such seat");
        }
        if let Some(end) = s.end {
            game.set_end(end);
        }
        Ok(Table { game, pace: s.pace, white: s.white, offer: s.offer, offered: s.offered, left: s.left, since: s.since, strength: s.strength, untimed: s.untimed, later: s.later, offered_later: s.offered_later, pot: s.pot, backs: s.backs, hints: s.hints, hint: s.hint })
    }
}

impl From<Table> for Saved {
    fn from(t: Table) -> Saved {
        Saved {
            pace: t.pace,
            white: t.white,
            moves: t.game.moves().to_vec(),
            end: t.game.end(),
            offer: t.offer,
            offered: t.offered,
            left: t.left,
            since: t.since,
            strength: t.strength,
            untimed: t.untimed,
            later: t.later,
            offered_later: t.offered_later,
            pot: t.pot,
            backs: t.backs,
            hints: t.hints,
            hint: t.hint,
        }
    }
}

impl Table {
    fn side(&self, seat: usize) -> Side {
        if seat == self.white {
            Side::White
        } else {
            Side::Black
        }
    }

    fn seat(&self, side: Side) -> usize {
        match side {
            Side::White => self.white,
            Side::Black => 1 - self.white,
        }
    }

    fn to_move(&self) -> usize {
        self.seat(self.game.position().turn())
    }

    fn deadline(&self) -> u64 {
        if self.untimed {
            return u64::MAX;
        }
        self.since.saturating_add(self.left[self.to_move()])
    }

    /// How many moves `seat` has made.
    fn made(&self, seat: usize) -> usize {
        let n = self.game.moves().len();
        match self.side(seat) {
            Side::White => n.div_ceil(2),
            Side::Black => n / 2,
        }
    }
}

impl Rules for Table {
    const GAME: NightGame = NightGame::Chess;
    const NAME: &'static str = "Kings of the Ice";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 2;
    const TURN_SECS: Option<u32> = None;
    const WATCHABLE: bool = true;

    /// Friends may play it for shells (live only: a by-post game is refused a stake).
    const POT: Pot = Pot::May;
    /// The clock is what matters; a single think may take this long.
    const POT_TURN: u32 = 5 * 60;

    type Move = Play;
    type View = View;

    /// `options`: `pace`, `strength` (for buddies), `solo` (no clock), and
    /// `side` ("white" or "black") for the host; a surprise without it.
    fn new(_seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Self {
        let pace = options.get("pace").and_then(|v| Pace::deserialize(v).ok()).unwrap_or_default();
        let white = match options.get("side").and_then(Value::as_str) {
            Some("white") => 0,
            Some("black") => 1,
            _ => dice(2) as usize % 2,
        };
        let strength = options.get("strength").and_then(|v| Strength::deserialize(v).ok()).unwrap_or_default();
        let untimed = options.get("solo").and_then(Value::as_bool).unwrap_or(false);
        // The room says so itself for a table with a stake.
        let pot = options.get("pot").and_then(Value::as_bool).unwrap_or(false);
        let (offer, later) = (None, None);
        Table { game: Game::new(), pace, white, offer, offered: [None; 2], left: [pace.clock().0; 2], since: now, strength, untimed, later, offered_later: [None; 2], pot, backs: 0, hints: 0, hint: None }
    }

    fn slow(&self) -> bool {
        self.pace.by_post()
    }

    /// A buddy does not finish a friend's game of chess: leaving gives it up.
    fn gives_up(&self) -> bool {
        true
    }

    fn turn(&self) -> Vec<usize> {
        if self.game.end().is_some() {
            Vec::new()
        } else {
            vec![self.to_move()]
        }
    }

    fn play(&mut self, seat: usize, m: Play, now: u64, _: &mut Dice) -> bool {
        if seat > 1 || self.game.end().is_some() {
            return false;
        }
        // Too late: `tick` ends it.
        if now >= self.deadline() {
            return false;
        }
        let helped = self.untimed && self.strength != Strength::Walrus;
        match m {
            Play::Move(m) => {
                let to_move = self.to_move();
                if seat != to_move || self.game.play(m).is_err() {
                    return false;
                }
                // Moving on turns the other's offer down.
                if self.offer == Some(1 - seat) {
                    self.offer = None;
                }
                if self.later == Some(1 - seat) {
                    self.later = None;
                }
                self.hint = None;
                let (start, added) = self.pace.clock();
                self.left[seat] = if self.pace.by_post() || self.untimed {
                    start
                } else {
                    self.left[seat].saturating_sub(now.saturating_sub(self.since)) + added
                };
                self.since = now;
            }
            Play::Resign => self.game.resign(self.side(seat)),
            Play::OfferDraw => {
                // Once for each move of one's own.
                let made = self.made(seat);
                if self.offer.is_some() || self.offered[seat] == Some(made) {
                    return false;
                }
                (self.offer, self.offered[seat]) = (Some(seat), Some(made));
            }
            Play::AcceptDraw => {
                if self.offer != Some(1 - seat) {
                    return false;
                }
                self.game.agree_draw();
            }
            Play::DeclineDraw => {
                if self.offer != Some(1 - seat) {
                    return false;
                }
                self.offer = None;
            }
            Play::OfferLater => {
                // A live game between friends, for fun; once for each move of one's own.
                let made = self.made(seat);
                if self.untimed || self.pot || self.pace.by_post() || self.later.is_some() || self.offered_later[seat] == Some(made) {
                    return false;
                }
                (self.later, self.offered_later[seat]) = (Some(seat), Some(made));
            }
            Play::AcceptLater => {
                if self.later != Some(1 - seat) {
                    return false;
                }
                self.pace = Pace::Day3;
                (self.left, self.since, self.later) = ([self.pace.clock().0; 2], now, None);
            }
            Play::DeclineLater => {
                if self.later != Some(1 - seat) {
                    return false;
                }
                self.later = None;
            }
            Play::TakeBack => {
                // The player's own last move, and the answer to it if one came.
                let back = if seat == self.to_move() { 2 } else { 1 };
                if !helped || self.backs >= TAKE_BACKS || self.made(seat) == 0 {
                    return false;
                }
                let moves = self.game.moves();
                let Some(game) = Game::from_moves(&moves[..moves.len().saturating_sub(back)]) else { return false };
                self.game = game;
                self.backs += 1;
                (self.offer, self.offered, self.hint) = (None, [None; 2], None);
            }
            Play::Hint => {
                if !helped || self.hints >= HINTS || self.hint.is_some() || seat != self.to_move() {
                    return false;
                }
                let nodes = if cfg!(debug_assertions) { DEBUG_NODES } else { HINT_NODES };
                let style = Style { level: 3, temper: None, nodes: Some(nodes) };
                let seed = self.game.moves().len() as u64;
                let Some(thought) = think(&self.game, &style, seed, &AtomicBool::new(false)) else { return false };
                self.hint = Some(thought.play.from);
                self.hints += 1;
            }
        }
        true
    }

    fn view(&self, _: Option<usize>) -> View {
        View {
            white: self.white,
            moves: self.game.moves().to_vec(),
            end: self.game.end(),
            pace: self.pace,
            offer: self.offer.filter(|_| self.game.end().is_none()),
            left_ms: self.left,
            deadline: self.deadline(),
            counts: Rules::counts(self),
            strength: self.strength,
            untimed: self.untimed,
            later: self.later.filter(|_| self.game.end().is_none()),
            pot: self.pot,
            backs_left: TAKE_BACKS.saturating_sub(self.backs),
            hints_left: HINTS.saturating_sub(self.hints),
            hint: self.hint.filter(|_| self.game.end().is_none()),
        }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        Some(match self.game.end()? {
            End::Won { by, .. } => vec![self.seat(by)],
            End::Drawn(_) => Vec::new(),
        })
    }

    /// A finish on the board always counts; a game cut short, from 10 moves
    /// each.
    fn counts(&self) -> bool {
        let cut_short = matches!(
            self.game.end(),
            None | Some(End::Won { how: How::Resigned | How::Time | How::Left, .. }) | Some(End::Drawn(Draw::Agreed | Draw::TimeButNoMate))
        );
        !cut_short || self.game.moves().len() >= COUNTS_FROM
    }

    /// A mate early on is told of; it counts like any finish on the board.
    fn moment(&self) -> Option<Told> {
        let End::Won { by, how: How::Checkmate } = self.game.end()? else { return None };
        let loser = self.seat(by.other());
        let moves = self.made(loser);
        (moves <= QUICK_MATE).then(|| Told { word: "quick_mate", about: loser, by: Some(self.seat(by)), n: moves as u32 })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Play {
        let mut engine = self.strength.style(style);
        if cfg!(debug_assertions) {
            engine.nodes = Some(engine.nodes.map_or(DEBUG_NODES, |n| n.min(DEBUG_NODES)));
        }
        let seed = u64::from(dice(u32::MAX)) << 32 | u64::from(dice(u32::MAX));
        match think(&self.game, &engine, seed, &AtomicBool::new(false)) {
            Some(t) if self.offer == Some(1 - seat) && takes_draw(t.score, engine.temper, self.game.moves().len()) => {
                Play::AcceptDraw
            }
            Some(t) => Play::Move(t.play),
            // Only asked while the game is on.
            None => Play::Resign,
        }
    }

    fn quit(&mut self, seat: usize) {
        if seat <= 1 {
            self.game.left(self.side(seat));
        }
    }

    fn next_due(&self) -> Option<u64> {
        (self.game.end().is_none() && !self.untimed).then(|| self.deadline())
    }

    fn stood(&mut self, ms: u64) {
        // The draw offers are counted in moves, so the turn's start is the only time.
        self.since = self.since.saturating_add(ms);
    }

    fn tick(&mut self, now: u64, _: &mut Dice) {
        if self.game.end().is_none() && !self.untimed && now >= self.deadline() {
            self.left[self.to_move()] = 0;
            self.game.out_of_time(self.game.position().turn());
        }
    }
}

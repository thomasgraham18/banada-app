//! Chess at the friends' table: seats 0 and 1, the clocks, resigning and draw
//! offers, over `crate::rooms`.

use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{takes_draw, think, Draw, End, Game, How, Move, Side, Style};
use crate::{
    gamenight_result::NightGame,
    rooms::{BotStyle, Dice, Rules},
};

/// A game cut short counts from this many half-moves: 10 moves each.
const COUNTS_FROM: usize = 20;
const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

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
/// `"offer_draw"`, `"accept_draw"`, `"decline_draw"`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Play {
    Move(Move),
    Resign,
    OfferDraw,
    AcceptDraw,
    DeclineDraw,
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
}

impl TryFrom<Saved> for Table {
    type Error = &'static str;
    fn try_from(s: Saved) -> Result<Table, &'static str> {
        let mut game = Game::from_moves(&s.moves).ok_or("moves that are not a game")?;
        if s.white > 1 || s.offer.is_some_and(|o| o > 1) {
            return Err("no such seat");
        }
        if let Some(end) = s.end {
            game.set_end(end);
        }
        Ok(Table { game, pace: s.pace, white: s.white, offer: s.offer, offered: s.offered, left: s.left, since: s.since })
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

    type Move = Play;
    type View = View;

    /// `options`: `pace`, and `side` ("white" or "black") for the host; a
    /// surprise without it.
    fn new(_seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Self {
        let pace = options.get("pace").and_then(|v| Pace::deserialize(v).ok()).unwrap_or_default();
        let white = match options.get("side").and_then(Value::as_str) {
            Some("white") => 0,
            Some("black") => 1,
            _ => dice(2) as usize % 2,
        };
        Table { game: Game::new(), pace, white, offer: None, offered: [None; 2], left: [pace.clock().0; 2], since: now }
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
                let (start, added) = self.pace.clock();
                self.left[seat] = if self.pace.by_post() {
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

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Play {
        let engine = Style::new(style.skill.min(3), Some(style.temper));
        let seed = u64::from(dice(u32::MAX)) << 32 | u64::from(dice(u32::MAX));
        match think(&self.game, &engine, seed, &AtomicBool::new(false)) {
            Some(t) if self.offer == Some(1 - seat) && takes_draw(t.score, Some(style.temper), self.game.moves().len()) => {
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
        self.game.end().is_none().then(|| self.deadline())
    }

    fn tick(&mut self, now: u64, _: &mut Dice) {
        if self.game.end().is_none() && now >= self.deadline() {
            self.left[self.to_move()] = 0;
            self.game.out_of_time(self.game.position().turn());
        }
    }
}

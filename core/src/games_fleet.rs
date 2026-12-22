//! Under the Ice: two players hide four creatures under their own frozen
//! lake, then drill for the other's. Where the creatures lie is secret.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    buddy::Temper,
    gamenight_result::NightGame,
    rooms::{BotStyle, Dice, Rules, Told},
};

/// A lake is `SIDE` by `SIDE` cells, numbered row by row from the top.
pub const SIDE: usize = 8;
const CELLS: usize = SIDE * SIDE;
/// Kraken, Megalodon, Narwhal, Seal.
pub const LENS: [u8; 4] = [5, 4, 3, 2];
pub const NAMES: [&str; 4] = ["Kraken", "Megalodon", "Narwhal", "Seal"];
/// A game given up counts once each side has drilled this often.
const ENOUGH: usize = 10;
const PLACE_MS: u64 = 60_000;
const DRILL_MS: u64 = 20_000;
/// Drills the clock makes in a row for one seat before it has left.
const STRIKES: u8 = 3;

/// One creature: its left or top end, how long it is, and which way it lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ship {
    pub cell: u8,
    pub len: u8,
    pub down: bool,
}

impl Ship {
    fn inside(self) -> bool {
        let at = usize::from(self.cell);
        let along = if self.down { at / SIDE } else { at % SIDE };
        at < CELLS && (1..=SIDE).contains(&usize::from(self.len)) && along + usize::from(self.len) <= SIDE
    }

    /// The cells it covers; none if it sticks out of the lake.
    pub fn cells(self) -> impl Iterator<Item = u8> {
        let step = if self.down { SIDE as u8 } else { 1 };
        let n = if self.inside() { self.len } else { 0 };
        (0..n).map(move |i| self.cell + i * step)
    }

    pub fn covers(self, cell: u8) -> bool {
        self.cells().any(|c| c == cell)
    }

    fn crosses(self, other: Ship) -> bool {
        self.cells().any(|c| other.covers(c))
    }
}

/// May `ship` lie among `others`?
pub fn fits(ship: Ship, others: &[Ship]) -> bool {
    ship.inside() && !others.iter().any(|&o| ship.crosses(o))
}

fn fleet_ok(ships: &[Ship]) -> bool {
    ships.len() == LENS.len() && ships.iter().enumerate().all(|(i, &s)| s.len == LENS[i] && fits(s, &ships[..i]))
}

fn pick<T: Copy>(from: &[T], dice: &mut Dice) -> Option<T> {
    (!from.is_empty()).then(|| from[dice(from.len() as u32) as usize % from.len()])
}

/// Every way a creature `len` long could lie.
fn spots(len: u8) -> impl Iterator<Item = Ship> {
    (0..CELLS as u8).flat_map(move |cell| [false, true].map(|down| Ship { cell, len, down })).filter(|s| s.inside())
}

fn on_edge(cell: u8) -> bool {
    let (col, row) = (usize::from(cell) % SIDE, usize::from(cell) / SIDE);
    col == 0 || row == 0 || col == SIDE - 1 || row == SIDE - 1
}

/// All four creatures, hidden the way `temper` hides them.
fn hide(temper: Option<Temper>, dice: &mut Dice) -> Vec<Ship> {
    let mut ships: Vec<Ship> = Vec::new();
    for len in LENS {
        let mut open: Vec<Ship> = spots(len).filter(|&s| fits(s, &ships)).collect();
        let liked: Vec<Ship> = match temper {
            // Never at the edge.
            Some(Temper::Brave) => open.iter().copied().filter(|s| s.cells().all(|c| !on_edge(c))).collect(),
            // Along the edges.
            Some(Temper::Gremlin) => open.iter().copied().filter(|s| s.cells().all(on_edge)).collect(),
            _ => Vec::new(),
        };
        if !liked.is_empty() {
            open = liked;
        }
        ships.extend(pick(&open, dice));
    }
    ships
}

/// A random hiding place for all four.
pub fn shuffle(dice: &mut Dice) -> Vec<Ship> {
    hide(None, dice)
}

/// A drilled cell, and whether something was there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hole {
    pub cell: u8,
    pub bite: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Fleet {
    /// Each seat's creatures; empty until placed.
    ships: [Vec<Ship>; 2],
    /// The holes in each seat's lake, drilled by the other.
    holes: [Vec<Hole>; 2],
    turn: usize,
    /// The lake drilled last.
    last: Option<usize>,
    won: Option<usize>,
    /// Won because the other left.
    quit: bool,
    /// Against buddies: no clock, and their tells may be shown.
    #[serde(default)]
    solo: bool,
    /// When the clock acts, and when it was last set or looked at.
    #[serde(default)]
    due: Option<u64>,
    #[serde(default)]
    at: u64,
    #[serde(default)]
    strikes: [u8; 2],
}

/// Solo only: what a buddy's face may give away about its own lake.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tell {
    /// The last drill splashed right beside a creature.
    pub near: bool,
    /// The quarter the Kraken lies in: 0 and 1 the top, 2 and 3 the bottom.
    pub kraken: u8,
    /// A row that really holds a creature.
    pub row: u8,
}

/// What one seat may know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// Who has hidden their creatures.
    pub ready: [bool; 2],
    pub turn: usize,
    /// Your own creatures; empty for someone looking on.
    pub ships: Vec<Ship>,
    /// The creatures of each seat that have surfaced.
    pub surfaced: [Vec<Ship>; 2],
    /// The holes in each seat's lake, oldest first.
    pub holes: [Vec<Hole>; 2],
    /// The lake drilled last.
    pub last: Option<usize>,
    /// What is left on the clock; `None` with no limit.
    pub left_ms: Option<u64>,
    /// The other lake's secrets, for a solo buddy's face. Never sent online.
    pub tell: Option<Tell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Move {
    /// The four creatures, in the order of `LENS`.
    Place(Vec<Ship>),
    /// A cell of the other lake.
    Drill(u8),
}

fn drilled(holes: &[Hole], cell: u8) -> bool {
    holes.iter().any(|h| h.cell == cell)
}

impl Fleet {
    fn placing(&self) -> bool {
        self.ships.iter().any(Vec::is_empty)
    }

    fn surfaced(&self, seat: usize) -> Vec<Ship> {
        self.ships[seat].iter().copied().filter(|s| s.cells().all(|c| drilled(&self.holes[seat], c))).collect()
    }

    /// Set the clock going again, `ms` from `now`.
    fn wind(&mut self, now: u64, ms: u64) {
        self.at = now;
        self.due = (!self.solo && self.won.is_none()).then_some(now + ms);
    }

    fn drill(&mut self, seat: usize, cell: u8, now: u64) -> bool {
        let lake = 1 - seat;
        if self.placing() || seat != self.turn || usize::from(cell) >= CELLS || drilled(&self.holes[lake], cell) {
            return false;
        }
        let bite = self.ships[lake].iter().any(|s| s.covers(cell));
        self.holes[lake].push(Hole { cell, bite });
        self.last = Some(lake);
        if !bite {
            self.turn = lake;
        } else if self.surfaced(lake).len() == LENS.len() {
            self.won = Some(seat);
        }
        self.wind(now, DRILL_MS);
        true
    }

    fn tell(&self, lake: usize) -> Option<Tell> {
        let ships = self.ships.get(lake).filter(|s| self.solo && !s.is_empty())?;
        let kraken = ships.first()?;
        let mid = kraken.cells().nth(usize::from(kraken.len) / 2)?;
        let quarter = (usize::from(mid) / SIDE / (SIDE / 2) * 2 + usize::from(mid) % SIDE / (SIDE / 2)) as u8;
        let still = ships.iter().rev().find(|s| !s.cells().all(|c| drilled(&self.holes[lake], c)));
        let row = still.map_or(0, |s| s.cell / SIDE as u8);
        let beside = |a: u8, b: u8| {
            let (a, b) = (usize::from(a), usize::from(b));
            (a % SIDE).abs_diff(b % SIDE) + (a / SIDE).abs_diff(b / SIDE) == 1
        };
        let near = self.last == Some(lake) && self.holes[lake].last().is_some_and(|h| !h.bite && ships.iter().any(|s| s.cells().any(|c| beside(c, h.cell))));
        Some(Tell { near, kraken: quarter, row })
    }
}

/// How many ways the creatures still hidden could cover `cell`.
fn chances(cell: u8, hidden: &[u8], blocked: &[u8]) -> usize {
    hidden.iter().map(|&len| spots(len).filter(|s| s.covers(cell) && !s.cells().any(|c| blocked.contains(&c))).count()).sum()
}

/// A buddy's cell to drill, from what its seat is shown.
fn aim(view: &View, seat: usize, style: BotStyle, dice: &mut Dice) -> u8 {
    let lake = 1 - seat;
    let holes = &view.holes[lake];
    let sunk = &view.surfaced[lake];
    let free: Vec<u8> = (0..CELLS as u8).filter(|&c| !drilled(holes, c)).collect();
    let gone = |c: u8| sunk.iter().any(|s| s.covers(c));
    let bites: Vec<u8> = holes.iter().filter(|h| h.bite && !gone(h.cell)).map(|h| h.cell).collect();
    let hidden: Vec<u8> = LENS.into_iter().filter(|&l| !sunk.iter().any(|s| s.len == l)).collect();
    let blocked: Vec<u8> = holes.iter().filter(|h| !h.bite || gone(h.cell)).map(|h| h.cell).collect();
    let sleepy = style.temper == Temper::Sleepy;

    // Something bit: dig around it, unless it slips the buddy's mind.
    let forgets = (sleepy && dice(3) == 0) || (style.skill == 0 && dice(3) == 0);
    if !bites.is_empty() && !forgets {
        let (mut near, mut lined) = (Vec::new(), Vec::new());
        let bitten = |x: i32, y: i32| (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y) && bites.contains(&((y * SIDE as i32 + x) as u8));
        for &c in &free {
            let (x, y) = ((usize::from(c) % SIDE) as i32, (usize::from(c) / SIDE) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if bitten(x + dx, y + dy) {
                    near.push(c);
                    if bitten(x + 2 * dx, y + 2 * dy) {
                        lined.push(c);
                    }
                }
            }
        }
        // The young and the sleepy don't see the line.
        let best = if !lined.is_empty() && !sleepy && style.skill > 0 { &lined } else { &near };
        if let Some(c) = pick(best, dice) {
            return c;
        }
    }

    let spacing = match style.temper {
        Temper::Nosy | Temper::Chatty => 2,
        Temper::Gremlin => usize::from(hidden.iter().copied().max().unwrap_or(2)),
        _ => 1,
    };
    let mut pool: Vec<u8> = free.iter().copied().filter(|&c| (usize::from(c) % SIDE + usize::from(c) / SIDE).is_multiple_of(spacing)).collect();
    if style.temper == Temper::Brave {
        // From the middle outwards.
        let out = |c: u8| (2 * (usize::from(c) % SIDE)).abs_diff(SIDE - 1).max((2 * (usize::from(c) / SIDE)).abs_diff(SIDE - 1));
        let nearest = pool.iter().map(|&c| out(c)).min().unwrap_or(0);
        pool.retain(|&c| out(c) == nearest);
    }
    if pool.is_empty() {
        pool = free;
    }
    // The grown ones count where a creature could still fit.
    if !sleepy && (style.skill >= 3 || (style.skill == 2 && dice(3) > 0)) {
        let most = pool.iter().map(|&c| chances(c, &hidden, &blocked)).max().unwrap_or(0);
        pool.retain(|&c| chances(c, &hidden, &blocked) == most);
    }
    pick(&pool, dice).unwrap_or(0)
}

impl Rules for Fleet {
    const GAME: NightGame = NightGame::Fleet;
    const NAME: &'static str = "Under the Ice";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 2;
    // It keeps its own clock: a minute to place, then less for each drill.
    const TURN_SECS: Option<u32> = None;
    const WATCHABLE: bool = true;

    type Move = Move;
    type View = View;

    fn new(_seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Self {
        let turn = dice(2) as usize % 2;
        let solo = options["solo"] == true;
        let mut game = Fleet { ships: Default::default(), holes: Default::default(), turn, last: None, won: None, quit: false, solo, due: None, at: now, strikes: [0; 2] };
        game.wind(now, PLACE_MS);
        game
    }

    fn gives_up(&self) -> bool {
        true
    }

    fn turn(&self) -> Vec<usize> {
        if self.won.is_some() {
            Vec::new()
        } else if self.placing() {
            (0..2).filter(|&s| self.ships[s].is_empty()).collect()
        } else {
            vec![self.turn]
        }
    }

    fn play(&mut self, seat: usize, m: Move, now: u64, _dice: &mut Dice) -> bool {
        if self.won.is_some() || seat > 1 {
            return false;
        }
        match m {
            Move::Place(ships) => {
                if !self.ships[seat].is_empty() || !fleet_ok(&ships) {
                    return false;
                }
                self.ships[seat] = ships;
                if self.placing() {
                    // The other still has the rest of their minute.
                    self.at = now;
                } else {
                    self.wind(now, DRILL_MS);
                }
            }
            Move::Drill(cell) => {
                if !self.drill(seat, cell, now) {
                    return false;
                }
                self.strikes[seat] = 0;
            }
        }
        true
    }

    fn next_due(&self) -> Option<u64> {
        self.due.filter(|_| self.won.is_none())
    }

    fn tick(&mut self, now: u64, dice: &mut Dice) {
        if self.next_due().is_none_or(|t| now < t) {
            return;
        }
        if self.placing() {
            for seat in 0..2 {
                if self.ships[seat].is_empty() {
                    self.ships[seat] = shuffle(dice);
                }
            }
            self.wind(now, DRILL_MS);
            return;
        }
        let seat = self.turn;
        self.strikes[seat] += 1;
        if self.strikes[seat] >= STRIKES {
            Rules::quit(self, seat);
            return;
        }
        let free: Vec<u8> = (0..CELLS as u8).filter(|&c| !drilled(&self.holes[1 - seat], c)).collect();
        if let Some(cell) = pick(&free, dice) {
            self.drill(seat, cell, now);
        }
    }

    fn view(&self, seat: Option<usize>) -> View {
        View {
            ready: [!self.ships[0].is_empty(), !self.ships[1].is_empty()],
            turn: self.turn,
            ships: seat.and_then(|s| self.ships.get(s)).cloned().unwrap_or_default(),
            surfaced: [self.surfaced(0), self.surfaced(1)],
            holes: self.holes.clone(),
            last: self.last,
            left_ms: self.due.filter(|_| self.won.is_none()).map(|d| d.saturating_sub(self.at)),
            tell: seat.filter(|&s| s < 2).and_then(|s| self.tell(1 - s)),
        }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        self.won.map(|s| vec![s])
    }

    fn counts(&self) -> bool {
        !self.quit || self.holes.iter().all(|h| h.len() >= ENOUGH)
    }

    fn moment(&self) -> Option<Told> {
        let winner = self.won.filter(|&w| !self.quit && self.surfaced(w).is_empty())?;
        Some(Told { word: "clean_sheet", about: winner, by: None, n: 1 })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
        let view = Rules::view(self, Some(seat));
        if view.ships.is_empty() {
            Move::Place(hide(Some(style.temper), dice))
        } else {
            Move::Drill(aim(&view, seat, style, dice))
        }
    }

    fn quit(&mut self, seat: usize) {
        if self.won.is_none() && seat < 2 {
            self.won = Some(1 - seat);
            self.quit = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPERS: [Temper; 5] = [Temper::Sleepy, Temper::Nosy, Temper::Brave, Temper::Chatty, Temper::Gremlin];

    fn rolls(mut n: u32) -> impl FnMut(u32) -> u32 {
        move |m| {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            (n >> 16) % m
        }
    }

    fn rows(down_from: u8) -> Vec<Ship> {
        LENS.iter().enumerate().map(|(i, &len)| Ship { cell: (down_from + i as u8) * SIDE as u8, len, down: false }).collect()
    }

    /// Seat 0 in the top rows, seat 1 in the bottom ones, seat 0 to drill.
    fn game() -> Fleet {
        let mut g = Fleet::new(2, &Value::Null, 0, &mut |_| 0);
        assert!(g.play(0, Move::Place(rows(0)), 0, &mut |_| 0));
        assert!(g.play(1, Move::Place(rows(4)), 0, &mut |_| 0));
        g
    }

    fn drill(g: &mut Fleet, seat: usize, cell: u8) -> bool {
        g.play(seat, Move::Drill(cell), 0, &mut |_| 0)
    }

    #[test]
    fn placing_is_checked_and_both_go_at_once() {
        let mut g = Fleet::new(2, &Value::Null, 0, &mut |_| 0);
        assert_eq!(g.turn(), vec![0, 1]);
        assert!(!drill(&mut g, 0, 0));
        let mut over = rows(0);
        over[1].cell = 0;
        let mut out = rows(0);
        out[0].cell = 6;
        let mut short = rows(0);
        short.pop();
        for bad in [over, out, short] {
            assert!(!g.play(0, Move::Place(bad), 0, &mut |_| 0));
        }
        assert!(g.play(1, Move::Place(rows(4)), 0, &mut |_| 0));
        assert_eq!(g.turn(), vec![0]);
        assert!(!g.play(1, Move::Place(rows(0)), 0, &mut |_| 0));
    }

    #[test]
    fn a_bite_drills_again_and_a_splash_ends_the_turn() {
        let mut g = game();
        assert!(!drill(&mut g, 1, 0));
        assert!(drill(&mut g, 0, 32));
        assert_eq!(g.turn(), vec![0]);
        assert!(!drill(&mut g, 0, 32));
        assert!(!drill(&mut g, 0, 64));
        assert!(drill(&mut g, 0, 0));
        assert_eq!(g.turn(), vec![1]);
    }

    #[test]
    fn surfacing_them_all_wins_with_a_clean_sheet() {
        let mut g = game();
        for s in rows(4) {
            for c in s.cells() {
                assert!(drill(&mut g, 0, c));
            }
            assert!(Rules::view(&g, None).surfaced[1].contains(&s));
        }
        assert_eq!(g.winners(), Some(vec![0]));
        assert!(g.turn().is_empty());
        assert!(g.counts());
        assert_eq!(g.moment().map(|t| (t.word, t.about)), Some(("clean_sheet", 0)));
    }

    #[test]
    fn giving_up_early_does_not_count() {
        let mut g = game();
        Rules::quit(&mut g, 0);
        assert_eq!(g.winners(), Some(vec![1]));
        assert!(!g.counts());
        assert!(g.moment().is_none());
        let mut g = game();
        for i in 0..10 {
            assert!(drill(&mut g, 0, i));
            assert!(drill(&mut g, 1, 63 - i));
        }
        Rules::quit(&mut g, 1);
        assert!(g.counts());
    }

    #[test]
    fn hidden_creatures_never_leave_until_surfaced() {
        let mut g = game();
        // Seat 1's lake elsewhere must look the same to seat 0 and onlookers.
        let seen = |g: &Fleet, seat| serde_json::to_string(&Rules::view(g, seat)).unwrap();
        for seat in [Some(0), None] {
            let text = seen(&g, seat);
            for s in rows(4) {
                assert!(!text.contains(&serde_json::to_string(&s).unwrap()), "{text}");
            }
        }
        assert!(Rules::view(&g, None).ships.is_empty());
        assert!(drill(&mut g, 0, 0));
        assert!(drill(&mut g, 1, 63));
        let before = (seen(&g, Some(0)), seen(&g, None));
        g.ships[1] = rows(3);
        assert_eq!((seen(&g, Some(0)), seen(&g, None)), before);
    }

    #[test]
    fn the_clock_places_then_drills_and_three_in_a_row_forfeits() {
        let mut g = Fleet::new(2, &Value::Null, 1000, &mut |_| 0);
        assert_eq!(g.next_due(), Some(1000 + PLACE_MS));
        assert!(g.play(0, Move::Place(rows(0)), 5000, &mut |_| 0));
        assert_eq!(Rules::view(&g, None).left_ms, Some(PLACE_MS - 4000));
        g.tick(1000 + PLACE_MS, &mut |_| 0);
        assert!(!g.placing() && fleet_ok(&g.ships[1]));
        assert_eq!(g.next_due(), Some(1000 + PLACE_MS + DRILL_MS));
        // A bite winds it again.
        let seat = g.turn;
        let bite = g.ships[1 - seat][0].cell;
        assert!(g.play(seat, Move::Drill(bite), 70_000, &mut |_| 0));
        assert_eq!((g.turn, g.next_due()), (seat, Some(90_000)));
        let mut dice = rolls(5);
        while g.won.is_none() {
            let now = g.next_due().unwrap();
            g.tick(now, &mut dice);
        }
        assert!(g.quit && g.next_due().is_none() && g.strikes.contains(&STRIKES));
    }

    fn solo() -> Value {
        serde_json::json!({ "solo": true })
    }

    #[test]
    fn solo_has_no_clock_and_tells_are_only_solo() {
        for (options, is_solo) in [(Value::Null, false), (serde_json::json!({ "solo": false }), false), (solo(), true)] {
            let mut g = Fleet::new(2, &options, 0, &mut |_| 0);
            assert!(g.play(0, Move::Place(rows(0)), 0, &mut |_| 0));
            assert!(g.play(1, Move::Place(rows(4)), 0, &mut |_| 0));
            assert_eq!(g.next_due().is_none(), is_solo);
            // Just below the Seal, in the last row but one of creatures.
            assert!(drill(&mut g, 0, 58));
            for seat in [Some(0), Some(1), None] {
                let v = Rules::view(&g, seat);
                assert_eq!(v.left_ms.is_none(), is_solo);
                assert_eq!(v.tell.is_some(), is_solo && seat.is_some(), "{seat:?}");
            }
            if is_solo {
                let tell = Rules::view(&g, Some(0)).tell.unwrap();
                assert!(tell.near);
                assert_eq!((tell.kraken, tell.row), (2, 7));
            }
        }
    }

    #[test]
    fn buddies_hide_their_own_way() {
        let mut dice = rolls(3);
        for _ in 0..50 {
            let brave = hide(Some(Temper::Brave), &mut dice);
            assert!(fleet_ok(&brave) && brave.iter().all(|s| s.cells().all(|c| !on_edge(c))));
            assert!(fleet_ok(&hide(Some(Temper::Gremlin), &mut dice)));
        }
        assert!(fleet_ok(&shuffle(&mut |_| 0)));
    }

    #[test]
    fn games_between_buddies_end_with_legal_moves() {
        let mut dice = rolls(7);
        for temper in TEMPERS {
            for skill in 0..4 {
                let style = BotStyle { temper, skill };
                let mut g = Fleet::new(2, &Value::Null, 0, &mut dice);
                while g.winners().is_none() {
                    let seat = g.turn()[0];
                    let m = g.bot(seat, style, &mut dice);
                    assert!(g.play(seat, m, 0, &mut dice), "{temper:?} {skill}");
                }
            }
        }
    }
}

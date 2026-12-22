//! Icefall: two players drop ice blocks down seven chutes, and the first with
//! four in a line wins. Nothing here is hidden.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    buddy::Temper,
    gamenight_result::NightGame,
    rooms::{BotStyle, Dice, Rules, Told},
};

pub const COLS: usize = 7;
pub const ROWS: usize = 6;
const CELLS: usize = COLS * ROWS;

/// The columns, the middle first: where a line is likeliest.
const ORDER: [usize; COLS] = [3, 2, 4, 1, 5, 0, 6];
const WON: i32 = 100_000;

/// Which seat's block is in each cell, row by row from the bottom.
type Grid = [Option<u8>; CELLS];

#[derive(Serialize, Deserialize)]
pub struct Icefall {
    cells: Vec<Option<u8>>,
    turn: usize,
    /// The cell filled last.
    last: Option<u8>,
    /// The four that won.
    line: Vec<u8>,
    won: Option<usize>,
    /// The winner's last block landed where the other could have stopped it.
    missed: bool,
    #[serde(default)]
    solo: bool,
    /// Seeds a nosy buddy's choice, so that its eyes can be there first.
    #[serde(default)]
    salt: u32,
}

/// What both seats see: everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// `COLS * ROWS` cells, row by row from the bottom.
    pub cells: Vec<Option<u8>>,
    pub turn: usize,
    pub last: Option<u8>,
    pub line: Vec<u8>,
    /// Solo only: what `intent` needs to see where a nosy buddy will play.
    pub salt: Option<u32>,
}

/// The column to drop a block in.
pub type Move = u8;

fn grid(cells: &[Option<u8>]) -> Grid {
    std::array::from_fn(|i| cells.get(i).copied().flatten())
}

/// Where a block dropped in `col` lands.
pub fn landing(cells: &[Option<u8>], col: usize) -> Option<usize> {
    (col < COLS).then(|| (0..ROWS).map(|r| r * COLS + col).find(|&i| cells.get(i).is_some_and(Option::is_none))).flatten()
}

/// The line of four or more through `cell`, if its block makes one.
fn line_through(g: &Grid, cell: usize) -> Vec<u8> {
    let Some(who) = g[cell] else { return Vec::new() };
    let (col, row) = ((cell % COLS) as i32, (cell / COLS) as i32);
    for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
        let mut line = vec![cell as u8];
        for way in [1, -1] {
            for step in 1.. {
                let (c, r) = (col + dx * step * way, row + dy * step * way);
                if !(0..COLS as i32).contains(&c) || !(0..ROWS as i32).contains(&r) {
                    break;
                }
                let at = r as usize * COLS + c as usize;
                if g[at] != Some(who) {
                    break;
                }
                line.push(at as u8);
            }
        }
        if line.len() >= 4 {
            return line;
        }
    }
    Vec::new()
}

/// Would `who` make four by dropping in `col`?
fn wins(g: &Grid, col: usize, who: u8) -> bool {
    landing(g, col).is_some_and(|at| {
        let mut next = *g;
        next[at] = Some(who);
        !line_through(&next, at).is_empty()
    })
}

/// How good the board looks for `me`: every window of four that only one side
/// is in counts for that side.
fn worth(g: &Grid, me: u8, defence: i32) -> i32 {
    let mut total = 0;
    for row in 0..ROWS as i32 {
        for col in 0..COLS as i32 {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                let (end_c, end_r) = (col + dx * 3, row + dy * 3);
                if end_c >= COLS as i32 || !(0..ROWS as i32).contains(&end_r) {
                    continue;
                }
                let (mut mine, mut theirs) = (0, 0);
                for k in 0..4 {
                    match g[((row + dy * k) * COLS as i32 + col + dx * k) as usize] {
                        Some(w) if w == me => mine += 1,
                        Some(_) => theirs += 1,
                        None => {}
                    }
                }
                let weigh = |n: i32| [0, 1, 6, 40, 0][n as usize];
                if theirs == 0 {
                    total += weigh(mine);
                } else if mine == 0 {
                    total -= weigh(theirs) * defence / 10;
                }
            }
        }
    }
    total
}

/// Negamax with cut-offs: the value of the board for `who`, who is to move.
fn search(g: &mut Grid, who: u8, depth: u32, mut alpha: i32, beta: i32, defence: i32) -> i32 {
    if ORDER.iter().any(|&c| wins(g, c, who)) {
        return WON + depth as i32;
    }
    if depth == 0 {
        return worth(g, who, defence);
    }
    let mut best = None;
    for col in ORDER {
        let Some(at) = landing(g, col) else { continue };
        g[at] = Some(who);
        let value = -search(g, 1 - who, depth - 1, -beta, -alpha, defence);
        g[at] = None;
        best = Some(best.map_or(value, |b: i32| b.max(value)));
        alpha = alpha.max(value);
        if alpha >= beta {
            break;
        }
    }
    best.unwrap_or(0)
}

/// The columns where `who` would make four right now.
pub fn chances(cells: &[Option<u8>], who: u8) -> Vec<usize> {
    let g = grid(cells);
    (0..COLS).filter(|&c| wins(&g, c, who)).collect()
}

/// How many empty cells, reachable yet or not, would give `who` four: three in
/// a line with an open end.
pub fn open_threes(cells: &[Option<u8>], who: u8) -> usize {
    let g = grid(cells);
    (0..CELLS)
        .filter(|&at| {
            let mut next = g;
            next[at] = Some(who);
            g[at].is_none() && !line_through(&next, at).is_empty()
        })
        .count()
}

/// The column a nosy buddy is about to play: the same every time it is asked
/// about the same board.
pub fn intent(cells: &[Option<u8>], me: u8, last: Option<u8>, skill: u8, salt: u32) -> u8 {
    let mut n = cells.iter().fold(salt, |n, c| n.wrapping_mul(31).wrapping_add(c.map_or(0, |s| u32::from(s) + 1)));
    let mut dice = move |m: u32| {
        n = n.wrapping_mul(1103515245).wrapping_add(12345);
        (n >> 16) % m.max(1)
    };
    choose(cells, me, last, BotStyle { temper: Temper::Nosy, skill }, &mut dice)
}

/// A buddy's column. Its age is how far ahead it looks, its temper how it
/// leans.
pub fn choose(cells: &[Option<u8>], me: u8, last: Option<u8>, style: BotStyle, dice: &mut Dice) -> u8 {
    let mut g = grid(cells);
    let open: Vec<usize> = ORDER.into_iter().filter(|&c| landing(&g, c).is_some()).collect();
    let Some(&first) = open.first() else { return 0 };
    // A win is always taken, and a loss stopped: only a sleepy baby or
    // fledgling looks the other way now and then.
    if let Some(&c) = open.iter().find(|&&c| wins(&g, c, me)) {
        return c as u8;
    }
    let dozing = style.temper == Temper::Sleepy && style.skill < 2 && dice(4) == 0;
    if !dozing {
        if let Some(&c) = open.iter().find(|&&c| wins(&g, c, 1 - me)) {
            return c as u8;
        }
    }
    // A gremlin's odd move.
    if style.temper == Temper::Gremlin && style.skill < 3 && dice(7) == 0 {
        return open[dice(open.len() as u32) as usize % open.len()] as u8;
    }
    let depth = [0, 1, 3, 5][usize::from(style.skill.min(3))];
    let defence = if style.temper == Temper::Brave { 6 } else { 12 };
    let copied = last.map(|cell| usize::from(cell) % COLS);
    let mut best = (i32::MIN, first);
    for &col in &open {
        let Some(at) = landing(&g, col) else { continue };
        g[at] = Some(me);
        let mut value = if depth == 0 { worth(&g, me, defence) } else { -search(&mut g, 1 - me, depth, -2 * WON, 2 * WON, defence) };
        g[at] = None;
        // A little noise, more in the young, so no two games go alike.
        value = value * 4 + dice(u32::from(4 - style.skill.min(3)) * 6) as i32;
        if style.temper == Temper::Nosy && Some(col) == copied {
            value += 10;
        }
        if value > best.0 {
            best = (value, col);
        }
    }
    best.1 as u8
}

impl Rules for Icefall {
    const GAME: NightGame = NightGame::FourInARow;
    const NAME: &'static str = "Icefall";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 2;
    const TURN_SECS: Option<u32> = Some(20);
    const WATCHABLE: bool = true;

    type Move = Move;
    type View = View;

    fn new(_seats: usize, options: &Value, _now: u64, dice: &mut Dice) -> Self {
        let turn = dice(2) as usize % 2;
        let solo = options["solo"] == true;
        Icefall { cells: vec![None; CELLS], turn, last: None, line: Vec::new(), won: None, missed: false, solo, salt: dice(u32::MAX) }
    }

    fn turn(&self) -> Vec<usize> {
        if self.winners().is_some() {
            Vec::new()
        } else {
            vec![self.turn]
        }
    }

    fn play(&mut self, seat: usize, col: Move, _now: u64, _dice: &mut Dice) -> bool {
        if self.winners().is_some() || seat != self.turn {
            return false;
        }
        let Some(at) = landing(&self.cells, usize::from(col)) else { return false };
        let before = grid(&self.cells);
        self.cells[at] = Some(seat as u8);
        self.last = Some(at as u8);
        self.line = line_through(&grid(&self.cells), at);
        if !self.line.is_empty() {
            self.won = Some(seat);
            // Was the winning cell open to the other on their last turn?
            let loser = 1 - seat as u8;
            self.missed = (0..COLS).any(|c| {
                landing(&before, c) == Some(at) && wins(&before, c, seat as u8) && before[at] != Some(loser)
            });
        }
        self.turn = 1 - self.turn;
        true
    }

    fn view(&self, _seat: Option<usize>) -> View {
        View { cells: self.cells.clone(), turn: self.turn, last: self.last, line: self.line.clone(), salt: self.solo.then_some(self.salt) }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        match self.won {
            Some(seat) => Some(vec![seat]),
            None => self.cells.iter().all(Option::is_some).then(Vec::new),
        }
    }

    fn moment(&self) -> Option<Told> {
        let winner = self.won.filter(|_| self.missed)?;
        Some(Told { word: "missed_three", about: 1 - winner, by: Some(winner), n: 1 })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
        if self.solo && style.temper == Temper::Nosy {
            return intent(&self.cells, seat as u8, self.last, style.skill, self.salt);
        }
        choose(&self.cells, seat as u8, self.last, style, dice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Icefall {
        Icefall::new(2, &Value::Null, 0, &mut |_| 0)
    }

    fn drop(g: &mut Icefall, cols: &[u8]) {
        for &c in cols {
            let seat = g.turn;
            assert!(g.play(seat, c, 0, &mut |_| 0), "column {c}");
        }
    }

    fn style(temper: Temper, skill: u8) -> BotStyle {
        BotStyle { temper, skill }
    }

    #[test]
    fn four_across_up_and_slanted_win() {
        for moves in [&[0, 0, 1, 1, 2, 2, 3][..], &[0, 1, 0, 1, 0, 1, 0], &[0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3]] {
            let mut g = game();
            drop(&mut g, moves);
            assert_eq!(g.winners(), Some(vec![0]), "{moves:?}");
            assert_eq!(g.view(None).line.len(), 4);
            assert!(g.turn().is_empty());
        }
    }

    #[test]
    fn no_dropping_out_of_turn_or_into_a_full_column() {
        let mut g = game();
        assert!(!g.play(1, 0, 0, &mut |_| 0));
        assert!(!g.play(0, 7, 0, &mut |_| 0));
        drop(&mut g, &[0, 0, 0, 0, 0, 0]);
        assert!(!g.play(g.turn, 0, 0, &mut |_| 0));
    }

    #[test]
    fn buddies_take_a_win_and_stop_one() {
        let mut g = game();
        drop(&mut g, &[0, 6, 0, 6, 0]);
        // Seat 1 to move against three in column 0.
        for temper in [Temper::Nosy, Temper::Brave, Temper::Chatty, Temper::Gremlin] {
            assert_eq!(g.bot(1, style(temper, 0), &mut |_| 1), 0, "{temper:?}");
        }
        drop(&mut g, &[5]);
        assert_eq!(g.bot(0, style(Temper::Sleepy, 3), &mut |_| 0), 0);
    }

    #[test]
    fn a_nosy_buddys_eyes_are_honest_and_only_solo() {
        let online = game();
        assert_eq!(online.view(Some(0)).salt, None);
        let mut g = Icefall::new(2, &serde_json::json!({ "solo": true }), 0, &mut |_| 0);
        drop(&mut g, &[3, 2]);
        let v = g.view(Some(0));
        let said = intent(&v.cells, 0, v.last, 1, v.salt.unwrap());
        assert_eq!(g.bot(0, style(Temper::Nosy, 1), &mut |_| 5), said);
    }

    #[test]
    fn threes_are_counted() {
        let mut g = game();
        drop(&mut g, &[0, 6, 1, 6, 2]);
        assert_eq!(chances(&g.cells, 0), vec![3]);
        assert_eq!(open_threes(&g.cells, 0), 1);
        assert_eq!(open_threes(&g.cells, 1), 0);
    }

    #[test]
    fn games_between_buddies_end_with_legal_moves() {
        let mut n = 7u32;
        let mut dice = move |m: u32| {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            (n >> 16) % m
        };
        for skill in 0..4 {
            let mut g = Icefall::new(2, &Value::Null, 0, &mut dice);
            while g.winners().is_none() {
                let seat = g.turn;
                let m = g.bot(seat, style(Temper::Chatty, skill), &mut dice);
                assert!(g.play(seat, m, 0, &mut dice));
            }
        }
    }
}

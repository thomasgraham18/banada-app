//! Dropping: by hand, held, in a line or on Auto, never under the floor by
//! what the player sees. And the numbers as they are typed and stepped. No
//! window needed.

use banada_core::shells::Shells;

use super::{board::{Board, MAX}, layout::Layout};
use crate::games::{economy, plinko, save::IglooSave};

/// Held, the next one comes this long after the first press, then this often.
const HELD_AFTER: f64 = 0.28;
const EVERY: f64 = 0.105;
/// Auto's beat.
const AUTO: f64 = 0.16;
/// The steps of "At once".
const MANY: [u64; 7] = [10, 25, 50, 100, 250, 500, 1000];

/// What Mr. Walrus says.
pub const HOUSE: &str = "On the house.";
pub const SMALLER: &str = "Try a smaller chip.";
pub const EMPTY: &str = "Your purse is empty.";
pub const FLOOR: &str = "That is your floor.";
pub const FILLS: &str = "Free chips when full.";
pub const POURS: &str = "Full! 90 free chips.";
pub const NEVER: &str = "Well. I never.";

/// Who is dropping, between frames.
#[derive(Clone, Default, Debug)]
pub struct Run {
    /// A line is going. With one saved and this off, it waits for T.
    pub running: bool,
    /// Asked for from under the floor: the line doesn't stop at it.
    free: bool,
    line_at: f32,
    pub auto: bool,
    next_auto: f64,
    /// Auto is at the floor.
    pub resting: bool,
    /// Drop is held, and the next one is due then.
    holding: Option<f64>,
}

impl Run {
    /// Drop is let go.
    pub fn release(&mut self) {
        self.holding = None;
    }
}

/// What a drop needs, for one go.
pub struct Table<'a> {
    pub save: &'a mut IglooSave,
    pub board: &'a mut Board,
    pub run: &'a mut Run,
    pub lay: &'a Layout,
    /// Where Auto and a line stop.
    pub floor: Shells,
    pub says: Vec<&'static str>,
    /// The free chips just came.
    pub poured: bool,
}

/// The purse as the player sees it: what is still falling isn't in it yet.
pub fn shown(save: &IglooSave, held: Shells) -> Shells {
    save.shells.saturating_sub(held)
}

impl Table<'_> {
    fn which(&self) -> usize {
        usize::from(self.save.plinko.chip).min(plinko::CHIPS.len() - 1)
    }

    fn over_floor(&self) -> bool {
        plinko::over_floor(self.save, self.which(), self.floor, self.board.held())
    }

    fn stop(&mut self) {
        (self.run.holding, self.run.auto, self.run.resting, self.run.running) = (None, false, false, false);
        self.save.plinko.line = 0;
    }

    /// One chip. False: none went.
    pub fn drop_one(&mut self) -> bool {
        if self.board.air() >= MAX {
            return false;
        }
        let which = self.which();
        let Some(drop) = plinko::drop(self.save, which, self.board.held()) else {
            // Nothing to drop with: Mr. Walrus, once everything has landed.
            if self.board.air() == 0 && economy::walrus(self.save) {
                self.says.push(HOUSE);
            } else {
                self.says.push(if shown(self.save, self.board.held()).is_zero() { EMPTY } else { SMALLER });
            }
            self.stop();
            return false;
        };
        self.board.release(self.lay, drop.fall, which as u8, false);
        self.board.fill = self.save.plinko.fill as f32;
        self.board.last_drop = self.board.time;
        if !drop.pour.is_empty() {
            self.board.rain(&drop.pour);
            self.poured = true;
            self.says.push(POURS);
        }
        true
    }

    /// Drop is pressed; `held` while it stays down.
    pub fn press(&mut self) {
        if self.drop_one() {
            self.run.holding = Some(self.board.time + HELD_AFTER);
        }
    }

    /// T: `many` more in line, or on with the one that waits.
    pub fn line_up(&mut self, many: u64) {
        let waits = self.save.plinko.line > 0 && !self.run.running;
        if !self.run.running {
            (self.run.free, self.run.line_at, self.run.running) = (!self.over_floor(), 1.0, true);
        }
        if !waits {
            self.save.plinko.line = self.save.plinko.line.saturating_add(many);
        }
    }

    /// Escape, or Stop.
    pub fn halt(&mut self) {
        (self.run.running, self.save.plinko.line) = (false, 0);
    }

    /// The A key: Stop while there is a line, else Auto on or off.
    pub fn auto_key(&mut self) {
        if self.save.plinko.line > 0 {
            self.halt();
            (self.run.auto, self.run.resting) = (false, false);
        } else {
            self.run.auto = !self.run.auto;
            self.run.resting = false;
            self.run.next_auto = self.board.time;
        }
    }

    /// Is there anything for `tick` to do?
    pub fn due(save: &IglooSave, run: &Run) -> bool {
        run.holding.is_some() || run.auto || run.running && save.plinko.line > 0
    }

    /// Every frame: what drops by itself.
    pub fn tick(&mut self, dt: f32) {
        if let Some(at) = self.run.holding.filter(|at| self.board.time >= *at) {
            if self.drop_one() {
                self.run.holding = Some((at + EVERY).max(self.board.time));
            }
        }
        self.pour(dt);
        // Over the ceiling Auto is off until the player starts it again. What
        // is in the air, and a line, finish.
        if self.run.auto && self.save.plinko.ceiling.is_some_and(|ceiling| shown(self.save, self.board.held()) > ceiling) {
            (self.run.auto, self.run.resting) = (false, false);
        }
        if self.run.auto && !self.run.running && self.board.time >= self.run.next_auto {
            if self.over_floor() {
                self.run.resting = false;
                self.drop_one();
            } else {
                // Waiting is no loss, and it goes on and waits again as idle
                // shells come in: Mr. Walrus says nothing while Auto is on.
                self.run.resting = true;
            }
            self.run.next_auto = self.board.time + AUTO;
        }
    }

    /// The line: as many as there's room for in the air, faster the longer it
    /// is.
    fn pour(&mut self, dt: f32) {
        if !self.run.running || self.save.plinko.line == 0 {
            self.run.running &= self.save.plinko.line > 0;
            return;
        }
        let rate = (29.0 + self.save.plinko.line as f32 / 12.0).min(70.0);
        self.run.line_at = (self.run.line_at + dt * rate).min(6.0);
        while self.run.line_at >= 1.0 && self.save.plinko.line > 0 && self.board.air() < MAX {
            self.run.line_at -= 1.0;
            if !self.run.free && !self.over_floor() {
                self.halt();
                if !self.run.auto {
                    self.says.push(FLOOR);
                }
            } else if self.drop_one() {
                self.save.plinko.line -= 1;
            } else {
                self.halt();
            }
        }
        self.run.running &= self.save.plinko.line > 0;
    }
}

/// A count in a few letters: "4,035", "12K", "1.2M", "18.4Qi".
pub fn brief(n: u64) -> String {
    let tenth = |of: u64| (n / (of / 10)) as f64 / 10.0;
    match n {
        0..10_000 => commas(Shells::from(n)),
        10_000..1_000_000 => format!("{}K", n / 1000),
        1_000_000..1_000_000_000 => format!("{}M", tenth(1_000_000)),
        1_000_000_000..1_000_000_000_000 => format!("{}B", tenth(1_000_000_000)),
        _ => Shells::from(n).short(),
    }
}

/// A key's words in capitals. A number keeps its letters: "DROP 18.4Qi".
pub fn capitals(words: &str) -> String {
    let word = |word: &str| if word.starts_with(|c: char| c.is_ascii_digit()) { word.to_owned() } else { word.to_uppercase() };
    words.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// Every digit, with commas.
pub fn commas(amount: Shells) -> String {
    let digits = amount.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The floor as its field shows it.
pub fn floor_words(floor: Shells) -> String {
    if floor.is_zero() { "None".into() } else { field_words(floor) }
}

/// An amount as its field shows it, never wider than the field: every digit,
/// a large round one by its name, any other large one in three digits.
pub fn field_words(n: Shells) -> String {
    let all = commas(n);
    if all.len() <= 11 {
        return all;
    }
    let (number, step) = n.as_typed();
    let named = Shells::step_names().nth(step).filter(|_| step > 0).map(|name| format!("{number} {name}"));
    named.filter(|words| words.len() <= 14).unwrap_or_else(|| n.short())
}

/// "250000", "250k", "1.5m", "3q", "3 quadrillion". Exact however large.
pub fn typed(text: &str) -> Option<Shells> {
    let text: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let at = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let (number, name) = text.split_at(at);
    let number = if number.starts_with('.') { format!("0{number}") } else { number.to_owned() };
    let step = match name {
        "" | "shells" => 0,
        "q" => 5,
        _ => Shells::step_names().enumerate().skip(1).find(|(step, full)| {
            let short = Shells::pow10(3 * *step as u32).times(10).short().to_lowercase();
            name == *full || short.strip_prefix("10") == Some(name)
        })?.0,
    };
    // Halves of a shell go: "2.5" is two.
    let number = if step == 0 { number.split('.').next().unwrap_or("").to_owned() } else { number };
    Shells::typed(&number, step)
}

/// The next of 0 and 1,000, 2,500, 5,000, 10,000, ... above or below `from`.
pub fn floor_step(from: Shells, up: bool) -> Shells {
    let rungs = (3..76).flat_map(|p| {
        let tens = Shells::pow10(p);
        [tens, tens.times(5).div_rem(2).0, tens.times(5)]
    });
    if up {
        rungs.into_iter().find(|r| *r > from).unwrap_or(from)
    } else {
        std::iter::once(Shells::ZERO).chain(rungs).take_while(|r| *r < from).last().unwrap_or(Shells::ZERO)
    }
}

/// A ceiling as picked: never under the floor, and nothing is none.
pub fn ceiling_at(picked: Shells, floor: Shells) -> Option<Shells> {
    (!picked.is_zero()).then(|| picked.max(floor))
}

/// The next ceiling up or down. From none, up is the first step over the
/// purse; under the floor there is none.
pub fn ceiling_step(ceiling: Option<Shells>, floor: Shells, purse: Shells, up: bool) -> Option<Shells> {
    match ceiling {
        None => up.then(|| floor_step(purse.max(floor), true)),
        Some(at) => Some(floor_step(at, up)).filter(|next| !next.is_zero() && *next >= floor),
    }
}

/// The step at or under half of `purse`: the floor until the player says.
pub fn half(purse: Shells) -> Shells {
    floor_step(purse.part(1, 2) + Shells::from(1u32), false)
}

/// The next step of "At once".
pub fn many_step(from: u64, up: bool) -> u64 {
    let next = if up { MANY.iter().find(|m| **m > from) } else { MANY.iter().rev().find(|m| **m < from) };
    next.copied().unwrap_or(from)
}

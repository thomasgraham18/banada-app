//! The Minecraft page's island: real blocks in space, in the look of the
//! Minecraft sticker, painted as shapes. It stands as far built as the
//! download is, and it is dug and built on with the game's own clicks: left
//! breaks, right places, middle picks. A house can be built of the nine
//! blocks in the row. Only what was changed is kept (`saved`, `restore`).
//!
//! Ported from the approved page (`island.js`): positions are that drawing's
//! own points (`BOX` is what shows of them); `View` puts them on the screen.
//! This file is what stands where and what a click does; `paint` draws it and
//! says what is under the pointer; `things` is who stands on it.

use std::{collections::BTreeMap, sync::LazyLock};

use eframe::egui::{pos2, vec2, Color32, PointerButton, Pos2, Rect, Vec2};

use crate::pal;

mod paint;
mod things;
#[cfg(test)]
mod tests;

pub use paint::icon;
pub use things::{Model, Spot, Thing};

/// How much smaller than the sticker's own blocks.
const S: f32 = 0.7;
/// Half a tile across and down, and one block's height.
const HW: f32 = 47.0 * S;
const HH: f32 = 24.0 * S;
const CH: f32 = 34.0 * S;
/// The back corner.
const ORIGIN: Pos2 = pos2(450.0, 160.0);
pub const SIDE: usize = 12;
const N: i32 = SIDE as i32;
/// The highest a block may be, from 0.
pub const TOP: i32 = 11;
/// How many blocks stand in each column (0: sea), row by row from the back.
const LAND: [[u8; SIDE]; SIDE] = [
    [0, 0, 2, 3, 3, 2, 2, 2, 1, 1, 0, 0],
    [0, 2, 3, 3, 2, 2, 2, 2, 2, 2, 1, 0],
    [2, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0],
    [1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0],
    [0, 1, 2, 2, 2, 2, 2, 2, 1, 1, 0, 0],
    [0, 0, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0],
];
/// The part of the drawing that shows.
pub const BOX: Rect = Rect { min: pos2(90.0, 15.0), max: pos2(810.0, 541.0) };
/// Seconds: a block falling into place, then giving a little.
const FALL: f64 = 0.33;
/// Seconds from a press until its block is down and heard.
const LANDS: f64 = 0.11;
const CHIP: f64 = 0.7;
const SHAKE: f64 = 0.55;
/// A button held acts again after the first, then after each next; sweeping
/// onto another block, no sooner than the last.
const FIRST_AGAIN: f64 = 0.42;
const AGAIN: f64 = 0.2;
const SWEEP: f64 = 0.09;
/// The download lays more than this at once: they just stand.
const QUIET: usize = 12;

/// Where the drawing's points go: fitted into the middle of a place.
#[derive(Clone, Copy, Debug)]
pub struct View {
    origin: Pos2,
    pub k: f32,
    /// Leans sideways, by this much for each point under `about` (something
    /// made of blocks, shaken).
    lean: f32,
    about: f32,
}

impl View {
    pub fn new(origin: Pos2, k: f32) -> View {
        View { origin, k, lean: 0.0, about: 0.0 }
    }

    pub fn fit(place: Rect) -> View {
        let k = (place.width() / BOX.width()).min(place.height() / BOX.height()).max(0.0);
        View::new(place.center() - BOX.center().to_vec2() * k, k)
    }

    fn leaning(self, lean: f32, about: f32) -> View {
        View { lean, about, ..self }
    }

    pub fn pos(self, p: Pos2) -> Pos2 {
        self.origin + vec2(p.x + self.lean * (p.y - self.about), p.y) * self.k
    }

    pub fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.pos(r.min), self.pos(r.max))
    }

    /// A screen position in the drawing's points.
    pub fn back(self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.k.max(f32::EPSILON)).to_pos2()
    }
}

/// The middle of the top of a block in column (x, y), `high` blocks under
/// that top.
pub fn at(x: usize, y: usize, high: f32) -> Pos2 {
    let (x, y) = (x as f32, y as f32);
    ORIGIN + vec2((x - y) * HW, (x + y) * HH - high * CH)
}

/// A corner in the world.
fn corner(x: f32, y: f32, z: f32) -> Pos2 {
    pos2(ORIGIN.x + (x - y) * HW, ORIGIN.y - HH + (x + y) * HH - z * CH)
}

/// A block's place: across to the right, across to the left, and up.
pub type Cell = (i32, i32, i32);

/// The middle of a cell's top.
fn top_of((x, y, z): Cell) -> Pos2 {
    corner(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 1.0)
}

/// What a block is, and how it sounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Snow,
    Earth,
    Ice,
    Stone,
    Wood,
    Lamp,
    Planks,
    Glass,
    Door,
    Roof,
}

/// The nine in the row, with their names. Earth is not one: snow turns into it
/// once something lies on it.
pub const ROW: [(Kind, &str); 9] = [
    (Kind::Snow, "Snow"),
    (Kind::Stone, "Stone"),
    (Kind::Wood, "Log"),
    (Kind::Planks, "Planks"),
    (Kind::Ice, "Ice"),
    (Kind::Glass, "Glass"),
    (Kind::Door, "Door"),
    (Kind::Roof, "Roof"),
    (Kind::Lamp, "Lamp"),
];

impl Kind {
    /// Does R turn it?
    pub fn turns(self) -> bool {
        matches!(self, Kind::Door | Kind::Roof)
    }

    /// The word it is saved under. A door and a roof say more (`Block::word`).
    fn word(self) -> &'static str {
        match self {
            Kind::Snow => "snow",
            Kind::Earth => "earth",
            Kind::Ice => "ice",
            Kind::Stone => "stone",
            Kind::Wood => "wood",
            Kind::Lamp => "lamp",
            Kind::Planks => "planks",
            Kind::Glass => "glass",
            Kind::Door => "door",
            Kind::Roof => "roof",
        }
    }
}

/// The way a roof rises, or a ridge along x or y.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rise {
    Px,
    Nx,
    Py,
    Ny,
    Rx,
    Ry,
}

/// The order R turns a roof through.
const DIRS: [Rise; 4] = [Rise::Px, Rise::Ny, Rise::Nx, Rise::Py];

impl Rise {
    const ALL: [(Rise, &str); 6] = [(Rise::Px, "+x"), (Rise::Nx, "-x"), (Rise::Py, "+y"), (Rise::Ny, "-y"), (Rise::Rx, "rx"), (Rise::Ry, "ry")];
}

/// What fills a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    /// The island's own, not touched.
    Land,
    Plain(Kind),
    /// `y`: it faces along y. `top`: the upper half.
    Door { y: bool, open: bool, top: bool },
    Roof(Rise),
}

impl Block {
    pub fn kind(self) -> Kind {
        match self {
            Block::Land => Kind::Snow,
            Block::Plain(kind) => kind,
            Block::Door { .. } => Kind::Door,
            Block::Roof(_) => Kind::Roof,
        }
    }

    /// Does it fill its cell, so that nothing behind it shows?
    fn full(self) -> bool {
        !matches!(self, Block::Plain(Kind::Glass) | Block::Door { .. } | Block::Roof(_))
    }

    /// As it is saved: `planks`, `door:y:open:top`, `roof:+x`.
    fn word(self) -> String {
        match self {
            Block::Land => String::new(),
            Block::Plain(kind) => kind.word().to_owned(),
            Block::Door { y, open, top } => format!("door:{}{}{}", if y { "y" } else { "x" }, if open { ":open" } else { "" }, if top { ":top" } else { "" }),
            Block::Roof(rise) => format!("roof:{}", Rise::ALL.iter().find(|r| r.0 == rise).map_or("+x", |r| r.1)),
        }
    }

    /// `None`: nothing known by that word.
    fn read(word: &str) -> Option<Block> {
        let mut parts = word.split(':');
        let block = match parts.next()? {
            "door" => {
                let y = match parts.next()? {
                    "y" => true,
                    "x" => false,
                    _ => return None,
                };
                let (mut open, mut top) = (false, false);
                for part in parts.by_ref() {
                    match part {
                        "open" => open = true,
                        "top" => top = true,
                        _ => return None,
                    }
                }
                Block::Door { y, open, top }
            }
            "roof" => {
                let way = parts.next()?;
                Block::Roof(Rise::ALL.iter().find(|r| r.1 == way)?.0)
            }
            word => Block::Plain([Kind::Snow, Kind::Earth, Kind::Ice, Kind::Stone, Kind::Wood, Kind::Lamp, Kind::Planks, Kind::Glass].into_iter().find(|k| k.word() == word)?),
        };
        parts.next().is_none().then_some(block)
    }
}

fn in_grid(x: i32, y: i32) -> bool {
    (0..N).contains(&x) && (0..N).contains(&y)
}

/// Every block of the whole island, as the download lays them: from the middle
/// out, bottom up.
static ORDER: LazyLock<Vec<Cell>> = LazyLock::new(|| {
    let mut all: Vec<Cell> = (0..N).flat_map(|y| (0..N).flat_map(move |x| (0..i32::from(LAND[y as usize][x as usize])).map(move |z| (x, y, z)))).collect();
    let far = |&(x, y, z): &Cell| f64::from(z) * 14.0 + f64::from(x - 6).hypot(f64::from(y - 6));
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all
});

/// How many blocks `share` of the island is, at least the first.
fn count(share: f32) -> usize {
    ((ORDER.len() as f32 * share.clamp(0.0, 1.0)).round() as usize).max(1)
}

/// Which side of a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Top,
    Left,
    Right,
}

/// What is under the pointer: someone standing there, the sea, or a side of a
/// block and where the next block would go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Aim {
    pub who: Option<usize>,
    pub cell: Cell,
    pub side: Side,
    pub sea: bool,
    pub put: Option<Cell>,
    pub door: bool,
}

impl Aim {
    /// What a sweep tells apart.
    fn spot(aim: Option<Aim>) -> Option<(Option<usize>, Cell, Side)> {
        aim.map(|a| (a.who, a.cell, a.side))
    }

    /// The block a left click would break.
    fn dig(self) -> Option<Cell> {
        (self.who.is_none() && !self.sea).then_some(self.cell)
    }
}

/// A sound to make, `after` seconds from now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heard {
    /// Broken out; else put down or picked.
    pub dug: bool,
    pub kind: Kind,
    pub after: f64,
    /// The blocks already under it: the higher, the higher it sounds.
    pub high: u8,
    /// Where across the island: -1 is all the way left, 1 right.
    pub pan: f32,
}

/// How far to the side something at `x` (the drawing's points) is heard.
fn pan(x: f32) -> f32 {
    ((x - 450.0) / 500.0).clamp(-0.6, 0.6)
}

/// A chip flying off a block.
#[derive(Clone, Copy, Debug)]
struct Chip {
    at: Pos2,
    by: Vec2,
    color: Color32,
    born: f64,
}

/// A button held down on the island.
#[derive(Clone, Copy, Debug)]
struct Held {
    right: bool,
    spot: Option<(Option<usize>, Cell, Side)>,
    since: f64,
    wait: f64,
}

/// Someone riding their column up and down.
#[derive(Debug)]
struct Rider {
    who: String,
    high: f32,
    speed: f32,
}

/// The island in play: what was changed, what is in the hand and what moves.
/// What was changed stays; the rest starts over with each visit of the page.
#[derive(Default)]
pub struct Isle {
    /// Cell to block, `None` where one was dug out. The island itself is never
    /// in here.
    edits: BTreeMap<Cell, Option<Block>>,
    /// Columns with anything in `edits`: their own land stands from the start.
    touched: [[bool; SIDE]; SIDE],
    /// How high the download has laid each column.
    laid: [[u8; SIDE]; SIDE],
    built: usize,
    /// Counts every change to `edits`, for whoever saves them.
    changes: u64,
    /// Showing the made-up house: not to be saved.
    example: bool,
    /// The chosen slot of the row, and how far R has turned it.
    slot: usize,
    turn: usize,
    /// When a slot was last chosen, for its name to show.
    chosen: Option<f64>,
    used: bool,
    /// Of the wheel, not yet a whole step.
    rolled: f32,
    held: Option<Held>,
    falls: BTreeMap<Cell, f64>,
    chips: Vec<Chip>,
    /// Where a block went into the sea, and when.
    rings: Vec<(Pos2, f64)>,
    shakes: Vec<(String, f64)>,
    riders: Vec<Rider>,
    /// egui's pass the page was last drawn in, and the time.
    pass: u64,
    last: f64,
}

impl Isle {
    /// The page is drawn in egui's pass `pass`. If it missed one, it was left
    /// meanwhile: nothing is in motion any more. False then.
    pub fn visit(&mut self, pass: u64) -> bool {
        let stayed = pass <= self.pass + 1;
        if !stayed {
            self.clean();
            (self.held, self.chosen, self.rolled) = Default::default();
        }
        self.pass = pass;
        stayed
    }

    fn clean(&mut self) {
        (self.laid, self.built) = Default::default();
        self.falls.clear();
        self.chips.clear();
        self.rings.clear();
        self.shakes.clear();
        self.riders.clear();
    }

    /// The download has come this far: lay the island's own blocks. A share
    /// that fell starts over. What was built stands on its own land already.
    pub fn build(&mut self, share: f32, now: f64, moves: bool) {
        let n = count(share);
        if n < self.built {
            self.clean();
        }
        let quiet = self.built == 0 || n - self.built > QUIET;
        for &(x, y, z) in &ORDER[self.built..n] {
            let laid = &mut self.laid[y as usize][x as usize];
            *laid = (*laid).max(z as u8 + 1);
            if moves && !quiet && !self.touched[y as usize][x as usize] {
                self.falls.insert((x, y, z), now);
            }
        }
        self.built = n;
        if !moves {
            self.falls.clear();
            self.chips.clear();
            self.rings.clear();
            self.shakes.clear();
        }
        self.falls.retain(|_, born| now - *born < FALL);
        self.chips.retain(|c| now - c.born < CHIP);
        self.rings.retain(|r| now - r.1 < CHIP);
        self.shakes.retain(|s| now - s.1 < SHAKE);
    }

    /// How much of the island is laid.
    pub fn share(&self) -> f32 {
        self.built as f32 / ORDER.len() as f32
    }

    /// Is anything still moving?
    pub fn moving(&self) -> bool {
        !(self.falls.is_empty() && self.chips.is_empty() && self.rings.is_empty() && self.shakes.is_empty())
    }

    /// What is in the cell, the island's own as `Block::Land`.
    fn raw(&self, (x, y, z): Cell) -> Option<Block> {
        if !in_grid(x, y) || z < 0 {
            return None;
        }
        if let Some(&edit) = self.edits.get(&(x, y, z)) {
            return edit;
        }
        let (x, y) = (x as usize, y as usize);
        let base = if self.touched[y][x] { LAND[y][x] } else { self.laid[y][x] };
        (z < i32::from(base)).then_some(Block::Land)
    }

    /// What the cell's block is to look at. Snow lies only in the open, like it
    /// does out there.
    pub fn block(&self, cell @ (x, y, z): Cell) -> Option<Block> {
        let mut block = self.raw(cell)?;
        if block == Block::Land {
            block = Block::Plain(match (LAND[y as usize][x as usize], z) {
                (1, _) => Kind::Ice,
                (_, 0) => Kind::Stone,
                _ => Kind::Snow,
            });
        }
        let covered = self.raw((x, y, z + 1)).is_some_and(Block::full);
        Some(if block == Block::Plain(Kind::Snow) && covered { Block::Plain(Kind::Earth) } else { block })
    }

    /// How many cells high column (x, y) stands.
    pub fn tall(&self, x: usize, y: usize) -> u8 {
        (0..=TOP).rev().find(|&z| self.raw((x as i32, y as i32, z)).is_some()).map_or(0, |z| z as u8 + 1)
    }

    /// Where something in column (x, y) has its feet.
    pub fn stand(&self, x: usize, y: usize) -> Pos2 {
        at(x, y, f32::from(self.tall(x, y).max(1)))
    }

    /// The block in the hand.
    pub fn hand(&self) -> Kind {
        ROW[self.slot].0
    }

    pub fn slot(&self) -> usize {
        self.slot
    }

    /// Take slot `n` of the row, round and round.
    pub fn choose(&mut self, n: isize, now: f64) {
        self.slot = n.rem_euclid(ROW.len() as isize) as usize;
        (self.turn, self.used, self.chosen) = (0, true, Some(now));
    }

    /// When the chosen block's name was last asked to show.
    pub fn chosen_at(&self) -> Option<f64> {
        self.chosen
    }

    /// R: the door or roof in the hand, a quarter further round.
    pub fn turn(&mut self) {
        if self.hand().turns() {
            self.turn = (self.turn + 1) % 4;
        }
    }

    /// The wheel moved `points` (down is more than nothing): a notch or
    /// thereabouts is one slot.
    pub fn roll(&mut self, points: f32, now: f64) {
        self.rolled += points;
        if self.rolled.abs() >= 40.0 {
            self.choose(self.slot as isize + self.rolled.signum() as isize, now);
            self.rolled = 0.0;
        }
    }

    /* ---- what is kept ---- */

    /// Counts up with every block put down, broken or swung.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Has anything been built or dug?
    pub fn has_built(&self) -> bool {
        !self.edits.is_empty()
    }

    /// The made-up house is shown: it is never to be saved.
    pub fn is_example(&self) -> bool {
        self.example
    }

    /// What was changed, as it is saved: `x,y,z` to a block, or to nothing
    /// where one was dug out.
    pub fn saved(&self) -> BTreeMap<String, String> {
        self.edits.iter().map(|(&(x, y, z), block)| (format!("{x},{y},{z}"), block.map_or_else(String::new, Block::word))).collect()
    }

    /// Take in what `saved` gave. Unknown blocks and cells are left out.
    pub fn restore<'a>(&mut self, saved: impl IntoIterator<Item = (&'a str, &'a str)>) {
        self.edits.clear();
        for (key, word) in saved {
            let mut parts = key.split(',').map(str::parse::<i32>);
            let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
            if !in_grid(x, y) || !(0..=TOP).contains(&z) {
                continue;
            }
            match Block::read(word) {
                Some(block) => self.edits.insert((x, y, z), Some(block)),
                None if word.is_empty() => self.edits.insert((x, y, z), None),
                None => None,
            };
        }
        self.falls.clear();
        self.touch();
    }

    /// Start over: everything built goes, and the island is whole again.
    pub fn clear(&mut self) {
        self.edits.clear();
        self.falls.clear();
        self.changed();
    }

    /// Show a small house made the way anyone could, instead of the player's
    /// own. Not saved.
    pub fn show_example(&mut self) {
        self.edits = example().into_iter().map(|(cell, block)| (cell, Some(block))).collect();
        self.example = true;
        self.falls.clear();
        self.touch();
    }

    fn touch(&mut self) {
        self.touched = Default::default();
        for &(x, y, _) in self.edits.keys() {
            self.touched[y as usize][x as usize] = true;
        }
    }

    fn changed(&mut self) {
        self.touch();
        self.changes += 1;
    }

    /* ---- who stands there ---- */

    pub fn shake(&mut self, who: &str, now: f64) {
        self.shakes.retain(|s| s.0 != who);
        self.shakes.push((who.to_owned(), now));
    }

    /// How far into its shake `who` is, 0 to 1.
    pub fn shaken(&self, who: &str, now: f64) -> Option<f32> {
        self.shakes.iter().find(|s| s.0 == who).map(|s| ((now - s.1) / SHAKE) as f32).filter(|t| *t < 1.0)
    }

    /// How high each of `things` is this frame: on its block, or on the way
    /// there on a little spring. The flag: some are still on the way.
    pub fn settle(&mut self, things: &[Thing], now: f64, moves: bool) -> (Vec<f32>, bool) {
        let d = (((now - self.last) / 0.016) as f32).clamp(0.0, 3.0);
        self.last = now;
        self.riders.retain(|r| things.iter().any(|t| t.who == r.who));
        let mut moving = false;
        let highs = things
            .iter()
            .map(|thing| {
                let ground = f32::from(self.tall(thing.spot.x, thing.spot.y).max(1));
                let n = self.riders.iter().position(|r| r.who == thing.who).unwrap_or_else(|| {
                    self.riders.push(Rider { who: thing.who.clone(), high: ground, speed: 0.0 });
                    self.riders.len() - 1
                });
                let rider = &mut self.riders[n];
                rider.speed = (rider.speed + (ground - rider.high) * 0.16 * d) * 0.74_f32.powf(d);
                rider.high += rider.speed * d;
                if !moves || (ground - rider.high).abs() < 0.004 && rider.speed.abs() < 0.004 {
                    (rider.high, rider.speed) = (ground, 0.0);
                } else {
                    moving = true;
                }
                rider.high
            })
            .collect();
        (highs, moving)
    }

    /* ---- placing ---- */

    /// Which way a roof rises here: like the roof beside it, on up from the
    /// one below it, else towards the middle of what is built.
    fn rise(&self, (x, y, z): Cell) -> Rise {
        let way = |a: i32, b: i32, c: i32| match self.raw((a, b, c)) {
            Some(Block::Roof(rise)) => Some(rise),
            _ => None,
        };
        if way(x - 1, y, z - 1) == Some(Rise::Px) && way(x + 1, y, z - 1) == Some(Rise::Nx) {
            return Rise::Ry;
        }
        if way(x, y - 1, z - 1) == Some(Rise::Py) && way(x, y + 1, z - 1) == Some(Rise::Ny) {
            return Rise::Rx;
        }
        for (a, b, rise) in [(-1, 0, Rise::Px), (1, 0, Rise::Nx), (0, -1, Rise::Py), (0, 1, Rise::Ny)] {
            if way(x + a, y + b, z - 1) == Some(rise) {
                return rise;
            }
        }
        for (a, b, along_x) in [(0, -1, true), (0, 1, true), (-1, 0, false), (1, 0, false)] {
            let Some(rise) = way(x + a, y + b, z) else { continue };
            let goes_on = match rise {
                Rise::Px | Rise::Nx => along_x,
                Rise::Py | Rise::Ny => !along_x,
                Rise::Rx => !along_x,
                Rise::Ry => along_x,
            };
            if goes_on {
                return rise;
            }
        }
        let (mut n, mut mx, mut my) = (0.0_f32, 0.0, 0.0);
        for (&(a, b, c), block) in &self.edits {
            if block.is_some() && c >= 2 && (a - x).abs() < 8 && (b - y).abs() < 8 {
                (n, mx, my) = (n + 1.0, mx + a as f32, my + b as f32);
            }
        }
        let (dx, dy) = if n > 0.0 { (mx / n - x as f32, my / n - y as f32) } else { (0.0, 0.0) };
        if dx.abs() >= dy.abs() {
            if dx > 0.0 { Rise::Px } else { Rise::Nx }
        } else if dy > 0.0 {
            Rise::Py
        } else {
            Rise::Ny
        }
    }

    /// What would stand where if the hand's block were placed at `cell` now:
    /// one block, two for a door, or nothing if it can't. Nobody standing
    /// there may be built over, and their head stays in the picture.
    fn plan(&self, cell @ (x, y, z): Cell, things: &[Thing]) -> Vec<(Cell, Block)> {
        let free = |z: i32, head: i32| {
            if !in_grid(x, y) || !(0..=TOP).contains(&z) || self.raw((x, y, z)).is_some() {
                return false;
            }
            let (u, v) = (x as usize, y as usize);
            if at(u, v, z as f32 + 1.0).y - HH < BOX.top() {
                return false;
            }
            let who = things.iter().find(|t| (t.spot.x, t.spot.y) == (u, v));
            who.is_none_or(|o| z <= i32::from(self.tall(u, v)) && at(u, v, (z + 1 + head) as f32).y - o.spot.h - 22.0 >= BOX.top())
        };
        if x + y > 20 || !free(z, 0) {
            return Vec::new();
        }
        match self.hand() {
            Kind::Door => {
                if !free(z + 1, 1) {
                    return Vec::new();
                }
                let beside = |a: i32, b: i32| self.raw((x + a, y + b, z)).is_some_and(|k| k.full() || k == Block::Plain(Kind::Glass));
                let y_way = (beside(-1, 0) || beside(1, 0) || !(beside(0, -1) || beside(0, 1))) != (self.turn % 2 == 1);
                let half = |top| Block::Door { y: y_way, open: false, top };
                vec![(cell, half(false)), ((x, y, z + 1), half(true))]
            }
            Kind::Roof => {
                let auto = self.rise(cell);
                let rise = if self.turn > 0 { DIRS[(DIRS.iter().position(|&d| d == auto).unwrap_or(0) + self.turn) % 4] } else { auto };
                vec![(cell, Block::Roof(rise))]
            }
            kind => vec![(cell, Block::Plain(kind))],
        }
    }

    fn burst(&mut self, from: Pos2, color: Color32, pieces: u8, born: f64) {
        self.chips.extend((0..pieces).map(|i| Chip {
            at: from,
            by: vec2((f32::from(i) - f32::from(pieces - 1) / 2.0) * 12.0, -22.0 + f32::from(u16::from(i) * 37 % 44)),
            color: if i % 3 == 0 { pal::cyan() } else { color },
            born,
        }));
    }

    fn dig(&mut self, cell @ (x, y, z): Cell, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let (u, v) = (x as usize, y as usize);
        // Nobody's last block is taken from under them.
        if let Some(who) = things.iter().find(|t| (t.spot.x, t.spot.y) == (u, v)) {
            if self.tall(u, v) == 1 {
                if moves {
                    self.shake(&who.who, now);
                }
                return None;
            }
        }
        let block = self.block(cell)?;
        // A door breaks whole.
        let other = match block {
            Block::Door { top, .. } => Some(if top { z - 1 } else { z + 1 }),
            _ => None,
        };
        for z in std::iter::once(z).chain(other) {
            if z < 0 {
                continue;
            }
            if z < i32::from(LAND[v][u]) {
                self.edits.insert((x, y, z), None);
            } else {
                self.edits.remove(&(x, y, z));
            }
            self.falls.remove(&(x, y, z));
        }
        self.changed();
        let from = at(u, v, z as f32 + 1.0);
        if moves {
            self.burst(from, paint::colors(block.kind())[0], 9, now);
        }
        Some(Heard { dug: true, kind: block.kind(), after: 0.0, high: 0, pan: pan(from.x) })
    }

    fn put(&mut self, cell @ (x, y, z): Cell, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let list = self.plan(cell, things);
        if list.is_empty() {
            return None;
        }
        for (cell, block) in list {
            self.edits.insert(cell, Some(block));
            if moves {
                self.falls.insert(cell, now);
            }
        }
        self.changed();
        let top = at(x as usize, y as usize, z as f32 + 1.0);
        let after = if moves { LANDS } else { 0.0 };
        if moves {
            let foot = top + vec2(0.0, CH);
            if z == 0 {
                self.rings.push((foot, now + after));
            } else {
                self.burst(foot, rgb(0xdb_eafe), 5, now + after);
            }
        }
        Some(Heard { dug: false, kind: self.hand(), after, high: (z - 1).max(0) as u8, pan: pan(top.x) })
    }

    /// A door opens or shuts, both halves.
    fn swing(&mut self, (x, y, z): Cell) -> Heard {
        let low = if matches!(self.raw((x, y, z)), Some(Block::Door { top: true, .. })) { z - 1 } else { z };
        for z in [low, low + 1] {
            if let Some(Block::Door { y: way, open, top }) = self.raw((x, y, z)) {
                self.edits.insert((x, y, z), Some(Block::Door { y: way, open: !open, top }));
            }
        }
        self.changed();
        Heard { dug: false, kind: Kind::Wood, after: 0.0, high: 0, pan: pan(top_of((x, y, z)).x) }
    }

    /// One break or one block down, at what is aimed at.
    fn act(&mut self, aim: Aim, right: bool, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        self.used = true;
        if right {
            self.put(aim.put?, things, now, moves)
        } else {
            self.dig(aim.dig()?, things, now, moves)
        }
    }

    /// Middle click: that very block comes into your hand, or what a tree or
    /// fire gives. Earth is snow once it lies open.
    fn pick(&mut self, aim: Option<Aim>, p: Pos2, things: &[Thing], now: f64) -> Option<Heard> {
        let aim = aim?;
        let kind = match aim.who {
            Some(n) => things[n].model?.gives()?,
            None => self.block(aim.dig()?)?.kind(),
        };
        let held = if kind == Kind::Earth { Kind::Snow } else { kind };
        let slot = ROW.iter().position(|r| r.0 == held)?;
        self.choose(slot as isize, now);
        Some(Heard { dug: false, kind, after: 0.0, high: 0, pan: pan(p.x) })
    }

    /// A button goes down at `p` (the drawing's points). `things` are who
    /// stands there.
    pub fn press(&mut self, button: PointerButton, p: Pos2, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let aim = self.target(p, things);
        let right = match button {
            PointerButton::Primary => false,
            PointerButton::Secondary => true,
            PointerButton::Middle => return self.pick(aim, p, things, now),
            _ => return None,
        };
        let aim = aim?;
        if let Some(n) = aim.who {
            let who = &things[n];
            if moves {
                self.shake(&who.who, now);
            }
            // What is made of blocks rustles.
            return (who.model.is_some() && !right).then(|| Heard { dug: true, kind: Kind::Snow, after: 0.0, high: 0, pan: pan(p.x) });
        }
        if right && aim.door {
            return Some(self.swing(aim.cell));
        }
        let heard = self.act(aim, right, things, now, moves);
        self.held = Some(Held { right, spot: Aim::spot(self.target(p, things)), since: now, wait: FIRST_AGAIN });
        heard
    }

    /// Every frame: a button still down acts again, and sweeping onto another
    /// block acts there; never on someone, nor twice into the same air.
    /// `down`: whether the left or (true) right one is.
    pub fn hold(&mut self, p: Option<Pos2>, down: impl Fn(bool) -> bool, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        self.held = self.held.filter(|h| down(h.right));
        let (held, p) = (self.held?, p?);
        let aim = self.target(p, things);
        let swept = Aim::spot(aim) != held.spot && now - held.since > SWEEP;
        if !swept && now - held.since < held.wait {
            return None;
        }
        let heard = aim.filter(|a| a.who.is_none() && !(held.right && a.door)).and_then(|a| self.act(a, held.right, things, now, moves));
        self.held = Some(Held { spot: Aim::spot(self.target(p, things)), since: now, wait: if swept { FIRST_AGAIN } else { AGAIN }, ..held });
        heard
    }

    /// Seconds until a held button acts again.
    pub fn again_in(&self, now: f64) -> Option<f64> {
        self.held.map(|h| (h.wait - (now - h.since)).max(0.0))
    }

    /// Would a click at `p` do something?
    pub fn clickable(&self, p: Pos2, things: &[Thing]) -> bool {
        self.target(p, things).is_some_and(|a| a.who.is_some() || !a.sea || a.put.is_some())
    }
}

/// A small house: log corners, plank walls, windows, a door, a gable roof with
/// a chimney, and a lamp post.
fn example() -> BTreeMap<Cell, Block> {
    let mut m = BTreeMap::new();
    let (a, b, c, d) = (4, 8, 4, 8);
    let planks = Block::Plain(Kind::Planks);
    let glass = Block::Plain(Kind::Glass);
    for x in a..=b {
        for y in c..=d {
            m.insert((x, y, 1), planks);
            if x > a && x < b && y > c && y < d {
                continue;
            }
            for z in 2..5 {
                let post = (x == a || x == b) && (y == c || y == d);
                m.insert((x, y, z), if post { Block::Plain(Kind::Wood) } else { planks });
            }
        }
    }
    for x in [5, 7] {
        m.insert((x, d, 3), glass);
    }
    for y in [5, 6, 7] {
        m.insert((b, y, 3), glass);
    }
    m.insert((6, d, 2), Block::Door { y: true, open: false, top: false });
    m.insert((6, d, 3), Block::Door { y: true, open: false, top: true });
    m.insert((6, 6, 2), Block::Plain(Kind::Lamp));
    for y in c..=d {
        for i in 0..2 {
            m.insert((a + i, y, 5 + i), Block::Roof(Rise::Px));
            m.insert((b - i, y, 5 + i), Block::Roof(Rise::Nx));
        }
        m.insert((6, y, 7), Block::Roof(Rise::Ry));
    }
    for y in [c, d] {
        for x in [5, 6, 7] {
            m.insert((x, y, 5), if x == 6 && y == d { glass } else { planks });
        }
        m.insert((6, y, 6), planks);
    }
    for z in 6..9 {
        m.insert((5, 4, z), Block::Plain(Kind::Stone));
    }
    m.insert((9, 9, 2), Block::Plain(Kind::Lamp));
    m.insert((3, 9, 2), Block::Plain(Kind::Snow));
    m.insert((4, 10, 2), Block::Plain(Kind::Snow));
    m
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

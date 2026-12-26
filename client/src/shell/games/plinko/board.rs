//! What moves on the board: the chips in the air, what the slots and blocks do
//! when touched, winnings rising and bits flying. The money is settled before
//! any of it is drawn (`games::plinko::drop`); this only acts the falls out.
//! No window needed.

use std::collections::VecDeque;

use banada_core::shells::Shells;

use super::layout::Layout;
use crate::games::plinko::{Fall, PAYS, ROWS};

const G: f32 = 2300.0;
const REACH: f32 = 23.0;
/// Chips in the air and waiting to pour, at most.
pub const MAX: usize = 420;
/// The chip of the free ones: each set's big chip.
pub const SPECIAL: u8 = 5;
/// The heat of a slot never gets past this, and it cools this fast.
const HOTTEST: f32 = 3.4;
const COOLS: f32 = 0.27;

pub const WARM: u32 = 0xfff3e0;
/// The five chips' colours, and the free ones'.
pub const INKS: [u32; 6] = [0x5ef2c2, 0x7ff0ff, 0xffb36b, 0xff7fb8, 0xb49cff, WARM];

/// A slot's colour, by what it pays.
pub fn slot_ink(k: usize) -> u32 {
    match PAYS[k] {
        1000.. => 0xff7fb8,
        100.. => 0xffb36b,
        20.. => 0x5ef2c2,
        10.. => 0x7ff0ff,
        _ => 0x8a96c8,
    }
}

/// How much a chip landing heats a slot.
fn heat(tenths: u64) -> f32 {
    match tenths {
        1000.. => 3.0,
        100.. => 1.15,
        40.. => 0.45,
        20.. => 0.24,
        10.. => 0.11,
        _ => 0.02,
    }
}

/// Dice for looks only: how a chip bounces never changes where it lands.
#[derive(Clone)]
pub struct Rand(pub u64);

impl Rand {
    /// 0 up to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The row from which the lamps wait at a 100x for a chip that can reach it.
const TEASE: usize = ROWS - 3;
/// And with no more chips than this in the air.
const TEASE_CROWD: usize = 20;

/// A chip on its way down, one leg at a time.
#[derive(Clone)]
pub struct Ball {
    pub fall: Fall,
    /// Which chip of the set, and whether it is a free one.
    pub chip: u8,
    pub rain: bool,
    pub row: usize,
    pub right: usize,
    x0: f32,
    y0: f32,
    /// The first hop's height (down below zero).
    kick: f32,
    vx: f32,
    vy: f32,
    t0: f64,
    t1: f64,
    long: f32,
    spin: f32,
    /// How it leans, and how far round it has turned at `t0`.
    pub lean: f32,
    turned: f32,
}

impl Ball {
    /// Where it is, `ago` seconds before `clock`.
    pub fn place(&self, clock: f64, ago: f32) -> (f32, f32) {
        let t = ((clock - self.t0) as f32 - ago).max(0.0);
        (self.x0 + self.vx * t, self.y0 + self.vy * t + G * t * t / 2.0)
    }

    pub fn angle(&self, clock: f64) -> f32 {
        self.turned + self.spin * (clock - self.t0) as f32
    }

    /// The next leg: from where it is, up a little, then down to the next
    /// block on its path, or into its slot.
    fn leg(&mut self, lay: &Layout, rand: &mut Rand, from: f64) {
        let dir = if self.fall.path >> self.row & 1 == 1 { 1.0 } else { -1.0 };
        let (x1, y1) = if self.row < ROWS {
            // A touch off centre, so you can't tell too soon where it goes.
            let a: f32 = dir * (0.08 + rand.roll() * 0.55);
            let peg = lay.peg(self.row, self.right as i32);
            (peg.x + a.sin() * REACH, peg.y - a.cos() * REACH)
        } else {
            (lay.slot_x(self.right) + (rand.roll() - 0.5) * 26.0, lay.slots - 8.0)
        };
        let up = if self.row > 0 { 70.0 + rand.roll() * 125.0 } else { self.kick };
        self.t0 = from;
        self.long = ((up + (up * up + 2.0 * G * (y1 - self.y0)).max(0.0).sqrt()) / G).max(0.05);
        self.t1 = self.t0 + f64::from(self.long);
        self.vy = -up;
        self.vx = (x1 - self.x0) / self.long;
        self.spin = self.vx * 0.06 + (rand.roll() - 0.5) * 4.0;
    }
}

/// A slot's key: pressed down, glowing, how busy and how hot.
#[derive(Clone, Copy, Default)]
pub struct Key {
    pub y: f32,
    pub down: f32,
    pub glow: f32,
    pub busy: f32,
    pub heat: f32,
}

/// Winnings rising from slot `k`.
#[derive(Clone)]
pub struct Pop {
    pub k: usize,
    pub sum: Shells,
    pub at: f64,
    pub born: f64,
}

/// A spark, or a chip thrown up by a big one.
#[derive(Clone, Copy)]
pub struct Bit {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub g: f32,
    pub ink: u32,
    pub life: f32,
    pub age: f32,
    pub chip: bool,
    pub size: f32,
    pub turn: f32,
}

/// What just happened, for the sounds, lights and buddies.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A block of `row`, so many more steps right than left, at `x`, touched
    /// `ago` seconds before the frame.
    Block { row: usize, steps: i32, x: f32, ago: f32 },
    /// The last rows, and it is still at the edge.
    Close,
    Landed { k: usize, x: f32, ago: f32 },
}

impl Event {
    pub fn ago(self) -> f32 {
        match self {
            Event::Block { ago, .. } | Event::Landed { ago, .. } => ago,
            Event::Close => 0.0,
        }
    }
}

#[derive(Clone)]
pub struct Board {
    /// Real seconds, and the game's own, which run slower for a close one.
    pub time: f64,
    pub clock: f64,
    pace: f32,
    pub balls: Vec<Ball>,
    /// Free chips and when each leaves the mouth.
    pub waiting: VecDeque<(f64, Fall)>,
    pub keys: [Key; ROWS + 1],
    /// How lately each block was hit, and in what colour.
    pub hit: [[(f32, u32); ROWS + 2]; ROWS],
    pub pops: Vec<Pop>,
    pub bits: Vec<Bit>,
    /// What the 100x that is up paid, and since when.
    pub banner: Option<(Shells, f64)>,
    /// The row and path of the one everybody holds their breath for.
    close: Option<u16>,
    /// The path and 100x slot of the chip the lamps wait for, while it can
    /// still get there.
    tease: Option<(u16, usize)>,
    /// Landed since the page was first opened: won, and dropped.
    pub won: Shells,
    pub lost: Shells,
    /// The most a chip has been seen to win.
    pub best: Shells,
    /// The arch, in drops, and when one last went in.
    pub fill: f32,
    pub last_drop: f64,
    pub rand: Rand,
}

impl Default for Board {
    fn default() -> Self {
        Board {
            time: 0.0,
            clock: 0.0,
            pace: 1.0,
            balls: Vec::new(),
            waiting: VecDeque::new(),
            keys: Default::default(),
            hit: [[(0.0, 0); ROWS + 2]; ROWS],
            pops: Vec::new(),
            bits: Vec::new(),
            banner: None,
            close: None,
            tease: None,
            won: Shells::ZERO,
            lost: Shells::ZERO,
            best: Shells::ZERO,
            fill: 0.0,
            last_drop: 0.0,
            rand: Rand(0x2545_f491_4f6c_dd1d),
        }
    }
}

impl Board {
    pub fn air(&self) -> usize {
        self.balls.len() + self.waiting.len()
    }

    pub fn raining(&self) -> bool {
        !self.waiting.is_empty() || self.balls.iter().any(|b| b.rain)
    }

    /// Winnings already in the purse that are still to land.
    pub fn held(&self) -> Shells {
        self.balls.iter().map(|b| b.fall.wins).chain(self.waiting.iter().map(|w| w.1.wins)).sum()
    }

    pub fn closing(&self) -> bool {
        self.close.is_some()
    }

    /// The 100x slot a chip may still reach with three rows to go.
    pub fn teasing(&self) -> Option<usize> {
        self.tease.map(|t| t.1)
    }

    /// Send `fall` out of the mouth.
    pub fn release(&mut self, lay: &Layout, fall: Fall, chip: u8, rain: bool) {
        let x0 = lay.cx + (self.rand.roll() - 0.5) * if rain { 84.0 } else { 44.0 };
        let kick = if rain { self.rand.roll() * 60.0 } else { -60.0 };
        let lean = self.rand.roll() * 6.3;
        let mut ball = Ball { fall, chip, rain, row: 0, right: 0, x0, y0: lay.top + 14.0, kick, vx: 0.0, vy: 0.0, t0: 0.0, t1: 0.0, long: 0.0, spin: 0.0, lean, turned: lean };
        ball.leg(lay, &mut self.rand, self.clock);
        self.balls.push(ball);
    }

    /// The free chips line up.
    pub fn rain(&mut self, pour: &[Fall]) {
        let from = (self.clock + 0.5).max(self.waiting.back().map_or(0.0, |w| w.0));
        for (i, &fall) in pour.iter().enumerate() {
            let apart = if self.waiting.len() > pour.len() { 0.04 } else { 0.085 };
            self.waiting.push_back((from + i as f64 * apart, fall));
        }
        self.fill = 0.0;
    }

    /// The window changed: what is in the air goes where the board went.
    pub fn moved(&mut self, old: &Layout, new: &Layout) {
        for b in &mut self.balls {
            b.x0 += new.cx - old.cx;
            b.y0 = new.y0 + (b.y0 - old.y0) * new.dy / old.dy;
        }
    }

    /// `real` seconds go by. Unless `moves`, nothing slows.
    pub fn advance(&mut self, lay: &Layout, real: f32, moves: bool, events: &mut Vec<Event>) {
        self.time += f64::from(real);
        let slow = match (self.close, self.tease) {
            _ if !moves => 1.0,
            (Some(_), _) => 0.28,
            (None, Some(_)) => 0.2,
            (None, None) => 1.0,
        };
        self.pace += (slow - self.pace) * (real * 9.0).min(1.0);
        self.clock += f64::from(real * self.pace);
        while self.waiting.front().is_some_and(|w| w.0 <= self.clock) {
            if let Some((_, fall)) = self.waiting.pop_front() {
                self.release(lay, fall, SPECIAL, true);
            }
        }
        let crowd = self.air();
        let mut balls = std::mem::take(&mut self.balls);
        balls.retain_mut(|b| {
            while self.clock >= b.t1 {
                if self.step(lay, b, crowd, events) {
                    return false;
                }
            }
            true
        });
        self.balls = balls;
        self.settle(lay, real, moves);
        if let Some((_, k)) = self.tease {
            self.keys[k].glow = self.keys[k].glow.max(0.85);
        }
    }

    /// The chip reached the end of its leg: a block, or a slot (true).
    fn step(&mut self, lay: &Layout, b: &mut Ball, crowd: usize, events: &mut Vec<Event>) -> bool {
        let x = b.x0 + b.vx * b.long;
        let y = b.y0 + b.vy * b.long + G * b.long * b.long / 2.0;
        let ago = ((self.clock - b.t1) as f32 / self.pace).max(0.0);
        b.turned += b.spin * b.long;
        if b.row == ROWS {
            self.land(lay, b, x, ago, events);
            return true;
        }
        // The blocks of a row start one left of the board, see `draw::blocks`.
        self.hit[b.row][b.right + 1] = (1.0, INKS[if b.rain { 5 } else { usize::from(b.chip.min(4)) }]);
        events.push(Event::Block { row: b.row, steps: 2 * b.right as i32 - b.row as i32, x, ago });
        b.x0 = x;
        b.y0 = y;
        b.right += usize::from(b.fall.path >> b.row & 1);
        b.row += 1;
        // One chip at a time, and none in a long run of them: it would be in
        // slow motion much of the way.
        let edge = b.right == 0 || b.right == b.row;
        if b.row < ROWS && self.tease.is_some_and(|t| t.0 == b.fall.path) && !edge && !b.rain {
            self.tease = None;
        } else if (TEASE..ROWS).contains(&b.row) && edge && !b.rain && self.tease.is_none() && crowd <= TEASE_CROWD {
            self.tease = Some((b.fall.path, if b.right == 0 { 0 } else { ROWS }));
        }
        if b.row == ROWS - 1 && (b.right == 0 || b.right == b.row) && self.close.is_none() && !b.rain {
            self.close = Some(b.fall.path);
            events.push(Event::Close);
        }
        let from = b.t1;
        b.leg(lay, &mut self.rand, from);
        false
    }

    fn land(&mut self, lay: &Layout, b: &Ball, x: f32, ago: f32, events: &mut Vec<Event>) {
        let (k, won) = (b.fall.slot(), b.fall.wins);
        let tenths = PAYS[k];
        // The busier the slot, the softer each knock, so a pour holds it down
        // instead of shaking it.
        let p = &mut self.keys[k];
        let soft = 1.0 / (1.0 + p.busy * 0.7);
        p.busy += 1.0;
        p.down = p.down.max(0.35 + 0.65 * soft);
        p.glow = p.glow.max(0.3 + 0.7 * soft);
        p.heat = (p.heat + heat(tenths)).min(if tenths < 10 { p.heat.max(0.3) } else { HOTTEST });
        if self.tease.is_some_and(|t| t.0 == b.fall.path) && !b.rain {
            self.tease = None;
        }
        if self.close == Some(b.fall.path) && !b.rain {
            self.close = None;
        }
        self.count(b.fall, b.rain);
        events.push(Event::Landed { k, x, ago });
        if tenths >= 20 {
            let time = self.time;
            if let Some(pop) = self.pops.iter_mut().find(|p| p.k == k && time - p.at < 0.45) {
                pop.sum += won;
                pop.at = time;
            } else {
                if let Some(old) = self.pops.iter().position(|p| p.k == k) {
                    self.pops.remove(old);
                }
                self.pops.push(Pop { k, sum: won, at: time, born: time });
            }
        }
        if tenths >= 100 {
            self.burst(lay, lay.slot_x(k), slot_ink(k), tenths >= 1000);
        }
        if tenths >= 1000 {
            self.banner = Some((won, self.time));
        }
    }

    /// A chip that has landed, or never will on screen, in tonight's numbers.
    fn count(&mut self, fall: Fall, free: bool) {
        self.won += fall.wins;
        if !free {
            self.lost += fall.chip;
        }
        self.best = self.best.max(fall.wins);
    }

    fn burst(&mut self, lay: &Layout, x: f32, ink: u32, big: bool) {
        let n = if big { 70 } else { 16 };
        for i in 0..n {
            let a = -std::f32::consts::FRAC_PI_2 + (self.rand.roll() - 0.5) * if big { 1.9 } else { 1.5 };
            let v = if big { 700.0 } else { 380.0 } * (0.5 + self.rand.roll());
            let toward = if big { (lay.cx - x) * 0.8 } else { 0.0 };
            let (size, turn) = (3.0 + self.rand.roll() * 4.0, self.rand.roll() * 6.0);
            self.bits.push(Bit { x, y: lay.slots, vx: a.cos() * v + toward, vy: a.sin() * v, g: 900.0, ink, life: if big { 2.2 } else { 0.8 }, age: 0.0, chip: big && i % 2 == 1, size, turn });
        }
    }

    /// A spark rising off something hot.
    pub fn ember(&mut self, x: f32, y: f32, vx: f32, vy: f32, g: f32, heat: f32) {
        let ink = if heat > 2.5 { 0xff8a7a } else if heat > 1.8 { 0xb49cff } else { 0xffb36b };
        let (life, size) = (0.9 + self.rand.roll() * 0.6, 1.4 + self.rand.roll() * 2.0);
        self.bits.push(Bit { x, y, vx, vy, g, ink, life, age: 0.0, chip: false, size, turn: 0.0 });
    }

    /// Keys come up and cool, blocks go dark, bits fall.
    fn settle(&mut self, lay: &Layout, dt: f32, moves: bool) {
        let soft = 1.0 - (-dt * 26.0).exp();
        for k in 0..=ROWS {
            let p = &mut self.keys[k];
            p.busy *= (-dt * 1.6).exp();
            p.down *= (-dt * 7.0).exp();
            p.glow *= (-dt * 3.0).exp();
            p.heat *= (-dt * COOLS).exp();
            p.y += (p.down * 5.0 - p.y) * soft;
            let hot = p.heat;
            if hot > 0.8 && moves && self.rand.roll() < dt * hot * 7.0 {
                let x = lay.slot_x(k) - 28.0 + self.rand.roll() * 56.0;
                let (vx, vy) = ((self.rand.roll() - 0.5) * 50.0, -70.0 - self.rand.roll() * 90.0 * hot);
                self.ember(x, lay.slots - 6.0, vx, vy, -40.0, hot);
            }
        }
        for v in self.hit.iter_mut().flatten() {
            v.0 = if v.0 > 0.03 { v.0 * (-dt * 6.0).exp() } else { 0.0 };
        }
        self.bits.retain_mut(|b| {
            b.age += dt;
            b.vy += b.g * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.age <= b.life
        });
        self.pops.retain(|p| self.time - p.at <= 1.1);
        if self.banner.is_some_and(|b| self.time - b.1 > 3.0) {
            self.banner = None;
        }
    }

    /// The page is left: the money is settled already, so what is in the air
    /// is only counted.
    pub fn clear(&mut self) {
        let balls = std::mem::take(&mut self.balls);
        balls.iter().for_each(|b| self.count(b.fall, b.rain));
        for (_, fall) in std::mem::take(&mut self.waiting) {
            self.count(fall, true);
        }
        (self.keys, self.hit, self.banner, self.close, self.tease) = (Default::default(), [[(0.0, 0); ROWS + 2]; ROWS], None, None, None);
        self.pops.clear();
        self.bits.clear();
    }

    /// Anything on the move.
    pub fn busy(&self) -> bool {
        self.air() > 0
            || !self.bits.is_empty()
            || !self.pops.is_empty()
            || self.banner.is_some()
            || self.keys.iter().any(|k| k.heat > 0.02 || k.down > 0.01 || k.glow > 0.02 || k.y > 0.05)
            || self.hit.iter().flatten().any(|h| h.0 > 0.0)
    }
}

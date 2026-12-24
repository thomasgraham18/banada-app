//! Polar Pulse without a window: the buddy on its floe, moved a fixed tick at
//! a time (48 to a beat), so the same inputs always give the same run. A run
//! is only the ticks at which Space went down or up; `replay` plays it back.
//! A site that one day keeps a friends' board can check a score with it.
//!
//! One button, and the ground says what it does: hop on the ice, hold to
//! rise under it, flap in the open air.

use serde::{Deserialize, Serialize};

use super::level::{Ground, Night, Thing};

/// Ticks in a cell (an eighth note).
pub const CELL: u32 = 24;
/// How far the floe goes in a tick, in scene units.
pub const SPEED: f32 = 5.0;
/// How high a block of ice is.
pub const BLOCK: f32 = 50.0;

/// A hop is 46 ticks long, just under a beat, and 112 high.
const HOP: f32 = 4.0 * 112.0 / 46.0;
const GRAVITY: f32 = 2.0 * HOP / 46.0;
/// A press this long before landing still hops, and so does one this long
/// after sliding off an edge.
const EARLY: u32 = 14;
const LATE: u32 = 8;
/// Low enough to count as a step up instead of a wall.
const STEP: f32 = 16.0;

const RISE: f32 = 0.13;
const SWIM: f32 = 2.6;
/// The water's bottom and top, for the buddy's lowest point.
pub const BED: f32 = -250.0;
const CEILING: f32 = -52.0;
/// How deep a dive goes in its first beat.
const DIVE: f32 = -140.0;

/// One flap a beat keeps its height.
const FLAP: f32 = 3.5;
const AIR_GRAVITY: f32 = 0.162;
const GLIDE: f32 = 2.0;
/// Below this it is in the sea.
pub const SEA: f32 = -150.0;
/// Flaps to spare over what the way through needs.
const SPARE: u32 = 2;

/// This close to a beat line is on the beat, in ticks.
pub const ON_BEAT: u32 = 6;

/// A run's inputs: everything needed to play it back.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    /// `Night::version`: a run on an older version of a Night can't be checked.
    pub version: u32,
    /// Owls and puffins have one flap more.
    pub wings: bool,
    /// When Space went down, up, down and so on, in ticks.
    pub presses: Vec<u32>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct World {
    pub tick: u32,
    /// The buddy's feet above the lowest ice.
    pub y: f32,
    pub v: f32,
    pub standing: bool,
    held: bool,
    /// Ticks left in which a press that came early still counts.
    wants: u32,
    /// Ticks since it last stood.
    fell: u32,
    /// Flaps left over this stretch of open air.
    pub flaps: u32,
    wings: bool,
    pub pearls: [bool; 3],
    /// Hops and flaps on the beat in a row.
    pub streak: u32,
    pub best_streak: u32,
    /// Cues hit, and the next one that isn't decided yet.
    hits: u32,
    next_cue: usize,
    hit_next: bool,
    /// When the last hop or flap was, and whether on the beat (for the eyes).
    pub last_press: Option<(u32, bool)>,
    pub crashed: bool,
    pub home: bool,
    pub presses: Vec<u32>,
}

impl World {
    /// The buddy's box: smaller than it looks, so near misses are misses.
    const HALF: f32 = 16.0;
    pub const TALL: f32 = 44.0;

    pub fn new(wings: bool) -> World {
        World {
            standing: true,
            wings,
            ..World::default()
        }
    }

    /// Whether every hop so far was on its beat.
    pub fn flawless(&self) -> bool {
        self.hits as usize == self.next_cue
    }

    /// The run cleared the Night with every hop on the beat.
    pub fn aurora(&self, night: &Night) -> bool {
        self.home && self.hits as usize == night.cues.len()
    }

    pub fn percent(&self, night: &Night) -> u32 {
        if self.home {
            100
        } else {
            (self.tick * 100 / night.len()).min(99)
        }
    }

    pub fn run(&self, night: &Night) -> Run {
        Run {
            version: night.version,
            wings: self.wings,
            presses: self.presses.clone(),
        }
    }

    /// One tick, with Space down or not.
    pub fn step(&mut self, night: &Night, held: bool) {
        if self.crashed || self.home {
            return;
        }
        let pressed = held && !self.held;
        if held != self.held {
            self.presses.push(self.tick);
        }
        self.held = held;
        let ground = night.ground_at(self.tick);
        if self.tick == 0 || night.ground_at(self.tick - 1) != ground {
            self.enter(night, ground);
        }
        match ground {
            Ground::Ice(_) => self.slide(night, pressed),
            Ground::Water => self.swim(night, held),
            Ground::Air => self.glide(night, pressed),
        }
        self.keep_time(night);
        self.touch(night);
        self.tick += 1;
        if self.tick >= night.len() && !self.crashed {
            self.home = true;
        }
    }

    fn enter(&mut self, night: &Night, ground: Ground) {
        if ground == Ground::Air {
            let (from, to) = night.zone(self.tick);
            let needs = night
                .cues
                .iter()
                .filter(|c| (from..to).contains(*c))
                .count() as u32;
            self.flaps = needs + SPARE + u32::from(self.wings);
            // A hop over the edge doesn't shoot it up: the air is thin.
            self.v = self.v.min(FLAP);
        }
        if !matches!(ground, Ground::Ice(_)) {
            self.standing = false;
            self.wants = 0;
        }
    }

    /// The ice under its nose.
    fn floor(&self, night: &Night) -> f32 {
        match night.ground_at(self.tick + 2) {
            // Its tail still holds on to an edge.
            Ground::Ice(h) => match night.ground_at(self.tick.saturating_sub(3)) {
                Ground::Ice(tail) if self.standing => f32::from(h.max(tail)) * BLOCK,
                _ => f32::from(h) * BLOCK,
            },
            _ => match night.ground_at(self.tick) {
                Ground::Ice(h) => f32::from(h) * BLOCK,
                _ => f32::MIN,
            },
        }
    }

    fn slide(&mut self, night: &Night, pressed: bool) {
        self.wants = if pressed {
            EARLY
        } else {
            self.wants.saturating_sub(1)
        };
        let floor = self.floor(night);
        if self.standing && self.y > floor {
            // Off an edge.
            self.standing = false;
            self.v = 0.0;
            self.fell = 0;
        }
        if pressed {
            self.judge(night);
        }
        let may_hop = self.standing || self.fell < LATE;
        if self.wants > 0 && may_hop {
            self.v = HOP;
            self.standing = false;
            self.wants = 0;
            self.fell = LATE;
        }
        if !self.standing {
            self.fell = self.fell.saturating_add(1);
            self.y += self.v - GRAVITY / 2.0;
            self.v -= GRAVITY;
        }
        if self.y <= floor && (self.v <= 0.0 || self.standing) {
            // Into the side of a block?
            if self.y < floor - STEP && !self.standing || self.standing && self.y < floor {
                self.crashed = true;
                return;
            }
            self.y = floor;
            self.v = 0.0;
            self.standing = true;
        } else if self.y < floor - STEP {
            self.crashed = true;
        }
    }

    fn swim(&mut self, night: &Night, held: bool) {
        let (from, to) = night.zone(self.tick);
        // Its first beat is the dive and its last the way back up.
        if self.tick < from + 2 * CELL {
            let left = (from + 2 * CELL - self.tick) as f32;
            self.y += (DIVE - self.y) / left;
            self.v = 0.0;
        } else if self.tick >= to - 2 * CELL {
            self.y -= self.y / (to - self.tick) as f32;
            self.v = 0.0;
        } else {
            self.v = (self.v + if held { RISE } else { -RISE }).clamp(-SWIM, SWIM);
            self.y += self.v;
            if !(BED..=CEILING).contains(&self.y) {
                self.y = self.y.clamp(BED, CEILING);
                self.v = 0.0;
            }
        }
    }

    fn glide(&mut self, night: &Night, pressed: bool) {
        if pressed && self.flaps > 0 {
            self.flaps -= 1;
            self.v = FLAP;
            self.judge(night);
        }
        self.y += self.v;
        self.v = (self.v - AIR_GRAVITY).max(-GLIDE);
        self.crashed |= self.y < SEA;
        // The far cliff: on it, or into it.
        if let Ground::Ice(h) = night.ground_at(self.tick + 2) {
            self.crashed |= self.y < f32::from(h) * BLOCK - STEP;
        }
    }

    /// Was that press on the beat?
    fn judge(&mut self, night: &Night) {
        let near = |line: u32| line.abs_diff(self.tick) <= ON_BEAT;
        // The next cue, or the one after if a late press belongs to that.
        let cue = night.cues.get(self.next_cue).is_some_and(|c| near(*c));
        self.hit_next |= cue;
        let beat = 2 * CELL;
        let on = cue || near((self.tick + CELL) / beat * beat);
        self.streak = if on { self.streak + 1 } else { 0 };
        self.best_streak = self.best_streak.max(self.streak);
        self.last_press = Some((self.tick, on));
    }

    /// A cue whose time is over was hit or missed.
    fn keep_time(&mut self, night: &Night) {
        while night
            .cues
            .get(self.next_cue)
            .is_some_and(|c| self.tick >= c + ON_BEAT)
        {
            if std::mem::take(&mut self.hit_next) {
                self.hits += 1;
            } else {
                self.streak = 0;
            }
            self.next_cue += 1;
        }
    }

    fn touch(&mut self, night: &Night) {
        // Nothing reaches further than this many ticks.
        const REACH: u32 = 12;
        let first = night.things.partition_point(|(t, _)| t + REACH < self.tick);
        for (at, thing) in night.things[first..]
            .iter()
            .take_while(|(t, _)| *t <= self.tick + REACH)
        {
            let away = at.abs_diff(self.tick) as f32 * SPEED;
            let base = match night.ground_at(*at) {
                Ground::Ice(h) => f32::from(h) * BLOCK,
                _ => 0.0,
            };
            self.crashed |= match thing {
                Thing::Spikes(n) => {
                    away < f32::from(*n) * 9.0 + Self::HALF - 7.0 && self.y < base + 30.0
                }
                Thing::Hole => away < 32.0 && self.y < base + 3.0,
                Thing::Gate(low, high) => {
                    away < 18.0 + Self::HALF && (self.y < *low || self.y + Self::TALL > *high)
                }
            };
        }
        for (have, (at, y)) in self.pearls.iter_mut().zip(&night.pearls) {
            const SIZE: f32 = 12.0;
            let away = at.abs_diff(self.tick) as f32 * SPEED;
            *have |=
                away < Self::HALF + SIZE && (self.y - SIZE..self.y + Self::TALL + SIZE).contains(y);
        }
    }
}

/// Play a run back. `None` if it was made on another version of the Night.
/// (The hook for a friends' board: a site can check a score this way.)
#[cfg_attr(not(test), allow(dead_code))]
pub fn replay(night: &Night, run: &Run) -> Option<World> {
    if run.version != night.version {
        return None;
    }
    let mut world = World::new(run.wings);
    let mut presses = run.presses.iter().peekable();
    let mut held = false;
    while !world.crashed && !world.home {
        if presses.next_if(|t| **t == world.tick).is_some() {
            held = !held;
        }
        world.step(night, held);
    }
    Some(world)
}

//! A Night: one text file (`nights/*.night`) that holds the obstacles and the
//! tune on the same grid, so they can't drift apart.
//!
//! The grid is the eighth note (a "cell"), eight to a bar. After a header and
//! the tunes come groups of four bars, each named after the tune that plays:
//!
//! ```text
//! A
//! ice .....1..|.1......|.....2..|.1...o..   1 2 3 spikes, o a thaw hole, g a gate
//! top ........|........|.1111...|........   how high the ice is; ~ water, ^ open air
//! tap ........|........|........|........   = hold to rise (water), x flap (air)
//! prl ........|........|........|...a....   a A a pearl high up, u d off the path
//! ```
//!
//! Every hazard sits on a grid line. On the ice the hop belongs one cell
//! before it, so hops fall on the beat and nobody has to write them down. In
//! the water and in the air the `tap` lane is the way through: it is played
//! once when the Night loads, and the gates are put around where that went.

use std::sync::OnceLock;

use super::world::{World, BLOCK, CELL};

/// Cells in a bar, and in a group.
pub const BAR: usize = 8;
const GROUP: usize = 4 * BAR;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    /// This many blocks high.
    Ice(u8),
    Water,
    Air,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Spikes(u8),
    /// Thin ice: not to be touched.
    Hole,
    /// Closed below the first and above the second height.
    Gate(f32, f32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tune {
    name: String,
    /// One chord per bar: root and thirds as semitones from the key's note.
    pub chords: Vec<[i32; 3]>,
    /// One character per cell.
    pub lead: Vec<u8>,
    /// One bar each, played in every bar.
    pub bass: Vec<u8>,
    pub drum: Vec<u8>,
    pub arp: Vec<u8>,
}

pub struct Night {
    pub name: String,
    pub bpm: f32,
    /// The key's note as a MIDI number, and whether it is a minor key.
    pub key: i32,
    pub minor: bool,
    pub ground: Vec<Ground>,
    /// By tick, in order.
    pub things: Vec<(u32, Thing)>,
    /// The ticks the hops and flaps belong on.
    pub cues: Vec<u32>,
    /// (tick, height) of the three pearls.
    pub pearls: Vec<(u32, f32)>,
    pub tunes: Vec<Tune>,
    /// Which tune each group of four bars plays.
    pub song: Vec<usize>,
    /// The inputs of the way through: when Space goes down and up.
    pub way: Vec<u32>,
    /// How high that way is at each tick.
    pub path: Vec<f32>,
    /// Which version of the file a stored run belongs to.
    pub version: u32,
}

pub(super) const FILES: [&str; 6] = [
    include_str!("nights/1-first-frost.night"),
    include_str!("nights/2-lantern-row.night"),
    include_str!("nights/3-seal-cove.night"),
    include_str!("nights/4-northern-lights.night"),
    include_str!("nights/5-whiteout.night"),
    include_str!("nights/6-the-long-night.night"),
];

/// All six, in order.
pub fn nights() -> &'static [Night] {
    static NIGHTS: OnceLock<Vec<Night>> = OnceLock::new();
    NIGHTS.get_or_init(|| {
        FILES
            .iter()
            .enumerate()
            .map(|(i, text)| Night::parse(text).unwrap_or_else(|e| panic!("Night {}: {e}", i + 1)))
            .collect()
    })
}

/// FNV-1a: only to tell two things apart.
fn fnv(bytes: impl IntoIterator<Item = u8>) -> u32 {
    bytes.into_iter().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// A hash of the lines that are played: tempo, gaps, the order of the groups
/// and their lanes. The music can change without stored runs going stale.
fn played(text: &str) -> u32 {
    let lines = text.lines().map(str::trim).filter_map(|line| match line.split_once(' ') {
        Some(("bpm" | "gaps" | "ice" | "top" | "tap" | "prl", _)) => Some(line),
        Some(_) => None,
        // A group. What it plays after a `:` is only music.
        None => line.split(':').next().filter(|l| !l.is_empty() && !l.starts_with('#')),
    });
    fnv(lines.flat_map(|l| l.bytes().chain([b'\n'])))
}

/// The six Nights as first released: (their lanes, the version their runs were
/// stored with, which was a hash of the whole file).
const FIRST_VERSIONS: [(u32, u32); 6] = [
    (0x63a6_17d4, 0x42b0_2499),
    (0x7067_40e7, 0x47f0_8e56),
    (0xcb4f_995b, 0xbcbf_cea9),
    (0xaea0_9b0a, 0x133c_a6fd),
    (0x1d1f_a7ca, 0x9e6c_a440),
    (0x7cb9_dcfe, 0xa019_a9e2),
];

/// Which version of a Night a run belongs to.
fn version(text: &str) -> u32 {
    let lanes = played(text);
    FIRST_VERSIONS.iter().find(|v| v.0 == lanes).map_or(lanes, |v| v.1)
}

/// Semitones of a scale's steps.
pub fn scale(minor: bool) -> [i32; 7] {
    if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] }
}

fn note(name: &str) -> Option<i32> {
    let mut letters = name.chars();
    let base = match letters.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    match letters.next() {
        None => Some(base),
        Some('#') => Some(base + 1),
        Some('b') => Some(base - 1),
        _ => None,
    }
}

/// "Am", "F", "C#m" as semitones above `key`.
fn chord(name: &str, key: i32) -> Option<[i32; 3]> {
    let (root, minor) = name.strip_suffix('m').map_or((name, false), |r| (r, true));
    let root = (note(root)? - key).rem_euclid(12);
    Some([root, root + if minor { 3 } else { 4 }, root + 7])
}

/// Four bars split by `|`, as one string of cells.
fn lane(text: &str, bars: usize) -> Result<Vec<u8>, String> {
    let parts: Vec<&str> = text.trim().split('|').collect();
    if parts.len() != bars || parts.iter().any(|p| p.len() != BAR) {
        return Err(format!("needs {bars} bars of {BAR}: {text}"));
    }
    Ok(parts.concat().into_bytes())
}

#[derive(Default)]
struct Lanes {
    ice: Vec<u8>,
    top: Vec<u8>,
    tap: Vec<u8>,
    prl: Vec<u8>,
}

impl Night {
    pub fn parse(text: &str) -> Result<Night, String> {
        let mut night = Night {
            name: String::new(),
            bpm: 0.0,
            key: 57,
            minor: true,
            ground: vec![],
            things: vec![],
            cues: vec![],
            pearls: vec![],
            tunes: vec![],
            song: vec![],
            way: vec![],
            path: vec![],
            version: version(text),
        };
        let mut gaps = [130.0, 140.0];
        let mut all = Lanes::default();
        let mut in_tune = false;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            let bad = || format!("can't read: {line}");
            match word {
                "night" => night.name = rest.to_owned(),
                "bpm" => night.bpm = rest.parse().map_err(|_| bad())?,
                "key" => {
                    let (name, kind) = rest.split_once(' ').ok_or_else(bad)?;
                    // Between G below and F sharp above middle C's A.
                    night.key = 55 + (note(name).ok_or_else(bad)? - 7).rem_euclid(12);
                    night.minor = kind == "minor";
                }
                "gaps" => {
                    let both: Vec<f32> = rest.split(' ').filter_map(|g| g.parse().ok()).collect();
                    gaps = both.try_into().map_err(|_| bad())?;
                }
                "tune" => {
                    in_tune = true;
                    let rest_bar = vec![b'.'; BAR];
                    night.tunes.push(Tune {
                        name: rest.to_owned(),
                        chords: vec![],
                        lead: vec![b'.'; GROUP],
                        bass: rest_bar.clone(),
                        drum: rest_bar.clone(),
                        arp: rest_bar,
                    });
                }
                "chords" | "lead" | "bass" | "drum" | "arp" if in_tune => {
                    let key = night.key;
                    let tune = night.tunes.last_mut().ok_or_else(bad)?;
                    match word {
                        "chords" => {
                            tune.chords = rest.split(' ').map(|c| chord(c, key)).collect::<Option<_>>().ok_or_else(bad)?;
                            if tune.chords.len() != 4 {
                                return Err(bad());
                            }
                        }
                        "lead" => tune.lead = lane(rest, 4)?,
                        "bass" => tune.bass = lane(rest, 1)?,
                        "drum" => tune.drum = lane(rest, 1)?,
                        _ => tune.arp = lane(rest, 1)?,
                    }
                }
                "ice" | "top" | "tap" | "prl" => {
                    let cells = lane(rest, 4)?;
                    let from = night.song.len().checked_sub(1).ok_or_else(bad)? * GROUP;
                    let lane = match word {
                        "ice" => &mut all.ice,
                        "top" => &mut all.top,
                        "tap" => &mut all.tap,
                        _ => &mut all.prl,
                    };
                    lane[from..].copy_from_slice(&cells);
                }
                name if rest.is_empty() => {
                    in_tune = false;
                    let tune = night.tunes.iter().position(|t| t.name == name).ok_or_else(bad)?;
                    night.song.push(tune);
                    let cells = night.song.len() * GROUP;
                    for lane in [&mut all.ice, &mut all.top, &mut all.tap, &mut all.prl] {
                        lane.resize(cells, b'.');
                    }
                }
                _ => return Err(bad()),
            }
        }
        if !(60.0..=240.0).contains(&night.bpm) || night.song.is_empty() {
            return Err("no tempo or no bars".into());
        }
        night.build(&all, gaps)?;
        Ok(night)
    }

    fn build(&mut self, lanes: &Lanes, gaps: [f32; 2]) -> Result<(), String> {
        let at = |i: usize| i as u32 * CELL;
        let bar = |i: usize| format!("bar {}, cell {}", i / BAR + 1, i % BAR + 1);
        self.ground = lanes
            .top
            .iter()
            .enumerate()
            .map(|(i, c)| match c {
                b'.' => Ok(Ground::Ice(0)),
                b'0'..=b'3' => Ok(Ground::Ice(c - b'0')),
                b'~' => Ok(Ground::Water),
                b'^' => Ok(Ground::Air),
                _ => Err(format!("unknown ground at {}", bar(i))),
            })
            .collect::<Result<_, _>>()?;
        // The hops: one cell before whatever they are for.
        let mut gates = vec![];
        for i in 1..self.ground.len() {
            let rises = matches!((self.ground[i - 1], self.ground[i]), (Ground::Ice(a), Ground::Ice(b)) if b > a);
            let on_ice = matches!(self.ground[i], Ground::Ice(_));
            let thing = match lanes.ice[i] {
                b'.' => None,
                n @ b'1'..=b'3' if on_ice => Some(Thing::Spikes(n - b'0')),
                b'o' if on_ice => Some(Thing::Hole),
                b'g' if !on_ice => {
                    gates.push(i);
                    None
                }
                _ => return Err(format!("that doesn't belong at {}", bar(i))),
            };
            if let Some(thing) = thing {
                self.things.push((at(i), thing));
            }
            if thing.is_some() || rises {
                self.cues.push(at(i - 1));
            }
            match (lanes.tap[i], self.ground[i]) {
                (b'.', _) => {}
                (b'x', Ground::Air) => self.cues.push(at(i)),
                (b'=', Ground::Water) => {
                    // One press for cells next to each other.
                    if self.way.last() == Some(&at(i)) {
                        self.way.pop();
                    } else {
                        self.way.push(at(i));
                    }
                    self.way.push(at(i + 1));
                }
                _ => return Err(format!("no tap belongs at {}", bar(i))),
            }
        }
        self.cues.sort_unstable();
        self.cues.dedup();
        if let Some(two) = self.cues.windows(2).find(|w| w[1] - w[0] < 2 * CELL && self.ground_at(w[1]) != Ground::Air) {
            return Err(format!("no time to land before {}", bar((two[1] / CELL) as usize)));
        }
        for cue in &self.cues {
            self.way.extend([*cue, cue + 4]);
        }
        self.way.sort_unstable();

        // Walk it once, then put the gates around that.
        let mut world = World::new(false);
        let mut way = self.way.iter().peekable();
        let mut held = false;
        for tick in 0..self.len() {
            while way.next_if(|t| **t == tick).is_some() {
                held = !held;
            }
            world.step(self, held);
            if world.crashed {
                return Err(format!("the way through ends at {}", bar((tick / CELL) as usize)));
            }
            self.path.push(world.y);
        }
        for i in gates {
            let gap = gaps[usize::from(self.ground[i] == Ground::Air)];
            // A steep way needs a taller gap: the buddy is in it for a while.
            let near = &self.path[at(i) as usize - 8..=at(i) as usize + 8];
            let (low, high) = near.iter().fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(*y), h.max(*y)));
            let spare = (gap - World::TALL) / 2.0;
            self.things.push((at(i), Thing::Gate(low - spare, high + World::TALL + spare)));
        }
        self.things.sort_by_key(|t| t.0);
        for (i, c) in lanes.prl.iter().enumerate().filter(|(_, c)| **c != b'.') {
            let base = match self.ground[i] {
                Ground::Ice(h) => f32::from(h) * BLOCK,
                _ => self.path[at(i) as usize],
            };
            let y = match c {
                b'a' => base + 134.0,
                b'A' => 196.0,
                b'u' => base + World::TALL / 2.0 + 72.0,
                b'd' => base + World::TALL / 2.0 - 72.0,
                _ => return Err(format!("unknown pearl at {}", bar(i))),
            };
            self.pearls.push((at(i), y));
        }
        if self.pearls.len() != 3 {
            return Err(format!("{} pearls instead of 3", self.pearls.len()));
        }
        Ok(())
    }

    /// Its length in ticks.
    pub fn len(&self) -> u32 {
        self.ground.len() as u32 * CELL
    }

    pub fn ground_at(&self, tick: u32) -> Ground {
        *self.ground.get((tick / CELL) as usize).unwrap_or(&Ground::Ice(0))
    }

    pub fn ticks_a_second(&self) -> f64 {
        f64::from(self.bpm) / 60.0 * f64::from(2 * CELL)
    }

    /// Where the water or the air around this tick begins and ends.
    pub fn zone(&self, tick: u32) -> (u32, u32) {
        let here = (tick / CELL) as usize;
        let kind = self.ground_at(tick);
        let from = self.ground[..=here.min(self.ground.len() - 1)].iter().rposition(|g| *g != kind).map_or(0, |i| i + 1);
        let to = self.ground[from..].iter().position(|g| *g != kind).map_or(self.ground.len(), |n| from + n);
        (from as u32 * CELL, to as u32 * CELL)
    }
}

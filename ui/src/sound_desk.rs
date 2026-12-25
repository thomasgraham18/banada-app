//! Plinko's mixing desk: the approved page's own (a WebAudio graph), in plain
//! numbers. Every sound goes in dry and, as much as it asks for, into a small
//! wooden room; a compressor lifts what is quiet and holds what is loud, which
//! is what makes the notes sing under the thocks; a curve rounds off peaks.
//! No Windows and no clock but the count of frames made. It is in this crate
//! because this one is built for speed.

use std::{
    f32::consts::{FRAC_PI_2, TAU},
    sync::Arc,
};

pub const RATE: u32 = 44_100;
/// How many sounds may ring at once.
const MOST: usize = 72;
/// The whole, before the compressor.
const OUT: f32 = 0.8;
/// The compressor hears this far ahead, so all of it comes out this much late.
pub const LOOKAHEAD: usize = (0.006 * RATE as f32) as usize;

/// How a sound is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub gain: f32,
    /// Times its own speed.
    pub rate: f32,
    /// -1 left to 1 right.
    pub pan: f32,
    /// How much of it goes into the room.
    pub room: f32,
}

struct Voice {
    wave: Arc<Vec<f32>>,
    start: u64,
    at: f32,
    rate: f32,
    dry: [f32; 2],
    wet: [f32; 2],
}

pub struct Desk {
    now: u64,
    voices: Vec<Voice>,
    room: Room,
    low: LowCut,
    hold: Compressor,
    volume: f32,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk { now: 0, voices: Vec::new(), room: Room::new(), low: LowCut::new(32.0), hold: Compressor::new(), volume: 1.0 }
    }
}

impl Desk {
    /// Frames made.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Is nothing playing or waiting?
    pub fn idle(&self) -> bool {
        self.voices.is_empty()
    }

    /// 1 is the page's.
    pub fn volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// Play `wave` from frame `start`.
    pub fn play(&mut self, wave: Arc<Vec<f32>>, start: u64, how: Play) {
        if self.voices.len() > MOST || wave.is_empty() {
            return;
        }
        let turn = (how.pan.clamp(-0.75, 0.75) + 1.0) / 2.0 * FRAC_PI_2;
        let dry = [turn.cos() * how.gain, turn.sin() * how.gain];
        self.voices.push(Voice { wave, start: start.max(self.now), at: 0.0, rate: how.rate, dry, wet: dry.map(|g| g * how.room) });
    }

    /// The next frames, left and right taking turns.
    pub fn render(&mut self, out: &mut [f32]) {
        for pair in out.as_chunks_mut::<2>().0 {
            let (mut dry, mut wet) = ([0.0f32; 2], [0.0f32; 2]);
            for v in &mut self.voices {
                if self.now < v.start {
                    continue;
                }
                let i = v.at as usize;
                if let Some(&a) = v.wave.get(i) {
                    let b = v.wave.get(i + 1).copied().unwrap_or(0.0);
                    let s = a + (b - a) * (v.at - i as f32);
                    for ear in 0..2 {
                        dry[ear] += s * v.dry[ear];
                        wet[ear] += s * v.wet[ear];
                    }
                }
                v.at += v.rate;
            }
            let room = self.room.next(wet);
            let sum = self.low.next(std::array::from_fn(|ear| (dry[ear] + room[ear] * 0.5) * OUT));
            *pair = self.hold.next(sum).map(|s| rounded(s * self.volume));
            self.now += 1;
        }
        self.voices.retain(|v| (v.at as usize) < v.wave.len());
    }
}

/// Peaks are rounded off instead of cut.
fn rounded(x: f32) -> f32 {
    let a = x.abs().min(1.0);
    x.signum() * if a < 0.6 { a } else { 0.6 + 0.3 * ((a - 0.6) / 0.3).tanh() }
}

/// WebAudio's high-pass, for what no speaker can do anything with.
struct LowCut {
    b: [f32; 3],
    a: [f32; 2],
    x: [[f32; 2]; 2],
    y: [[f32; 2]; 2],
}

impl LowCut {
    fn new(hz: f32) -> LowCut {
        let w = TAU * hz / RATE as f32;
        // Its Q of 1 is in dB.
        let alpha = w.sin() / (2.0 * 10f32.powf(1.0 / 20.0));
        let a0 = 1.0 + alpha;
        let b = (1.0 + w.cos()) / 2.0 / a0;
        LowCut { b: [b, -2.0 * b, b], a: [-2.0 * w.cos() / a0, (1.0 - alpha) / a0], x: [[0.0; 2]; 2], y: [[0.0; 2]; 2] }
    }

    fn next(&mut self, sum: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|ear| {
            let ([x1, x2], [y1, y2]) = (self.x[ear], self.y[ear]);
            let y = self.b[0] * sum[ear] + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
            (self.x[ear], self.y[ear]) = ([sum[ear], x1], [y, y1]);
            y
        })
    }
}

const THRESHOLD: f32 = -12.0;
const KNEE: f32 = 30.0;
const RATIO: f32 = 5.0;
const ATTACK: f32 = 0.004;
const RELEASE: f32 = 0.16;

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Chrome's `DynamicsCompressorNode` as it is, make-up gain and all.
struct Compressor {
    /// The knee's bend, and where it ends.
    k: f32,
    ends: (f32, f32),
    makeup: f32,
    /// How fast it lets go, by how far it is down.
    letting: [f32; 5],
    late: Vec<[f32; 2]>,
    at: usize,
    hears: f32,
    holds: f32,
    pace: f32,
    aims: f32,
    most: Option<f32>,
}

impl Compressor {
    fn new() -> Compressor {
        let mut c = Compressor {
            k: 5.0,
            ends: (0.0, 0.0),
            makeup: 1.0,
            letting: [0.0; 5],
            late: vec![[0.0; 2]; LOOKAHEAD],
            at: 0,
            hears: 0.0,
            holds: 1.0,
            pace: 1.0,
            aims: 0.0,
            most: None,
        };
        // The bend that leaves the knee at the ratio's slope.
        let (mut low, mut high) = (0.1f32, 10_000.0f32);
        for _ in 0..15 {
            let x = gain(THRESHOLD + KNEE);
            let slope = (db(c.knee(x * 1.001)) - db(c.knee(x))) / (db(x * 1.001) - db(x));
            if slope < 1.0 / RATIO {
                high = c.k;
            } else {
                low = c.k;
            }
            c.k = (low * high).sqrt();
        }
        c.ends = (THRESHOLD + KNEE, db(c.knee(gain(THRESHOLD + KNEE))));
        c.makeup = (1.0 / c.curve(1.0)).powf(0.6);
        // A curve through how long it takes at four depths.
        let y = [0.09, 0.16, 0.42, 0.98].map(|part| part * RELEASE * RATE as f32);
        c.letting = [
            y[0],
            -1.578_832 * y[0] + 2.330_583_7 * y[1] - 0.914_119_4 * y[2] + 0.162_367_75 * y[3],
            0.533_414_3 * y[0] - 1.272_736_8 * y[1] + 0.925_885_6 * y[2] - 0.186_563_1 * y[3],
            0.087_834_63 * y[0] - 0.169_416_3 * y[1] + 0.085_880_58 * y[2] - 0.004_298_914 * y[3],
            -0.042_416_885 * y[0] + 0.111_569_38 * y[1] - 0.097_646_765 * y[2] + 0.028_494_263 * y[3],
        ];
        c
    }

    fn knee(&self, x: f32) -> f32 {
        let from = gain(THRESHOLD);
        if x < from { x } else { from + (1.0 - (-self.k * (x - from)).exp()) / self.k }
    }

    /// What a level comes out as, before the make-up.
    fn curve(&self, x: f32) -> f32 {
        if x < gain(self.ends.0) { self.knee(x) } else { gain(self.ends.1 + (db(x) - self.ends.0) / RATIO) }
    }

    /// Every 32 frames: how fast it goes on, and where to.
    fn aim(&mut self) {
        self.aims = self.hears.clamp(0.0, 1.0).asin() / FRAC_PI_2;
        let apart = db(self.holds / self.aims);
        self.pace = if self.aims > self.holds {
            self.most = None;
            let x = 0.25 * (if apart.is_finite() { apart } else { -1.0 }.clamp(-12.0, 0.0) + 12.0);
            let frames = self.letting.iter().rev().fold(0.0, |sum, k| sum * x + k);
            gain(5.0 / frames)
        } else {
            let apart = if apart.is_finite() { apart } else { 1.0 };
            let most = self.most.map_or(apart, |m| m.max(apart));
            self.most = Some(most);
            1.0 - (0.25 / most.max(0.5)).powf(1.0 / (ATTACK * RATE as f32))
        };
    }

    fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if self.at.is_multiple_of(32) {
            self.aim();
        }
        let late = self.at % LOOKAHEAD;
        self.at += 1;
        let out = std::mem::replace(&mut self.late[late], frame);
        let loud = frame[0].abs().max(frame[1].abs());
        let wants = if loud <= 0.0001 { 1.0 } else { self.curve(loud) / loud };
        let part = if wants > self.hears { gain((-db(wants)).max(2.0) / (0.0025 * RATE as f32)) - 1.0 } else { 1.0 };
        self.hears = (self.hears + (wants - self.hears) * part).min(1.0);
        if self.pace < 1.0 {
            self.holds += (self.aims - self.holds) * self.pace;
        } else {
            self.holds = (self.holds * self.pace).min(1.0);
        }
        let whole = self.makeup * (FRAC_PI_2 * self.holds).sin();
        out.map(|s| s * whole)
    }
}

/// Frames the room's echoes are worked out in.
const PART: usize = 256;
const WIDE: usize = 2 * PART;
type Wave = [[f32; 2]; WIDE];

fn times(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

/// A Fourier transform, `turn` -1 there and 1 back.
fn fourier(x: &mut Wave, turns: &Wave, back: bool) {
    for i in 0..WIDE {
        let j = i.reverse_bits() >> (usize::BITS - WIDE.trailing_zeros());
        if i < j {
            x.swap(i, j);
        }
    }
    let mut half = 1;
    while half < WIDE {
        for block in x.chunks_exact_mut(2 * half) {
            let (a, b) = block.split_at_mut(half);
            for (i, (a, b)) in a.iter_mut().zip(b).enumerate() {
                let [c, s] = turns[i * (PART / half)];
                let t = times(*b, [c, if back { s } else { -s }]);
                (*a, *b) = ([a[0] + t[0], a[1] + t[1]], [a[0] - t[0], a[1] - t[1]]);
            }
        }
        half *= 2;
    }
}

/// A small wooden room, .7 s long and a little different in each ear: every
/// sound times the room, the first 6 ms directly and the rest in parts.
struct Room {
    turns: Box<Wave>,
    /// The first part, back to front, and the others transformed, for each ear.
    head: [Vec<f32>; 2],
    tail: [Vec<Wave>; 2],
    /// The last two parts that went in, and all of them transformed.
    heard: [Vec<f32>; 2],
    past: [Vec<Wave>; 2],
    newest: usize,
    at: usize,
    ready: Vec<[f32; 2]>,
    over: Vec<[f32; 2]>,
    /// Parts left until it is silent again.
    rings: usize,
}

impl Room {
    fn new() -> Room {
        let long = (0.7 * f64::from(RATE)) as usize;
        let turns: Box<Wave> = Box::new(std::array::from_fn(|i| {
            let a = TAU * i as f32 / WIDE as f32;
            [a.cos(), a.sin()]
        }));
        let mut dice = 20_251_225u32;
        let mut walls: [Vec<f32>; 2] = std::array::from_fn(|_| {
            let mut soft = 0.0f32;
            (0..long)
                .map(|i| {
                    dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    soft += ((dice >> 8) as f32 / (1u32 << 23) as f32 - 1.0 - soft) * 0.22;
                    soft * (-(i as f32) / long as f32 * 7.0).exp()
                })
                .collect()
        });
        // As loud as WebAudio makes any room.
        let power = walls.iter().flatten().map(|s| s * s).sum::<f32>() / (2 * long) as f32;
        walls.iter_mut().flatten().for_each(|s| *s *= 0.00125 / power.sqrt());
        let head = std::array::from_fn(|ear| walls[ear][..PART].iter().rev().copied().collect());
        let tail: [Vec<Wave>; 2] = std::array::from_fn(|ear| {
            let part = |part: &[f32]| {
                let mut x: Wave = std::array::from_fn(|i| [part.get(i).copied().unwrap_or(0.0) / WIDE as f32, 0.0]);
                fourier(&mut x, &turns, false);
                x
            };
            walls[ear][PART..].chunks(PART).map(part).collect()
        });
        let parts = tail[0].len();
        Room {
            turns,
            head,
            tail,
            heard: std::array::from_fn(|_| vec![0.0; WIDE]),
            past: std::array::from_fn(|_| vec![[[0.0; 2]; WIDE]; parts]),
            newest: 0,
            at: 0,
            ready: vec![[0.0; 2]; PART],
            over: vec![[0.0; 2]; PART],
            rings: 0,
        }
    }

    fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if frame != [0.0; 2] {
            self.rings = self.tail[0].len() + 3;
        }
        let mut out = self.ready[self.at];
        for ear in 0..2 {
            self.heard[ear][PART + self.at] = frame[ear];
            if self.rings > 0 {
                let heard = &self.heard[ear][self.at + 1..=self.at + PART];
                out[ear] += dot(heard, &self.head[ear]);
            }
        }
        self.at += 1;
        if self.at == PART {
            self.at = 0;
            self.part();
        }
        out
    }

    /// A part is full: work out what the walls make of it in the next one.
    fn part(&mut self) {
        let parts = self.tail[0].len();
        self.newest = (self.newest + parts - 1) % parts;
        for (heard, past) in self.heard.iter_mut().zip(&mut self.past) {
            heard.copy_within(PART.., 0);
            let x = &mut past[self.newest];
            if self.rings == 0 {
                *x = [[0.0; 2]; WIDE];
                continue;
            }
            *x = std::array::from_fn(|i| [if i < PART { heard[i] } else { 0.0 }, 0.0]);
            fourier(x, &self.turns, false);
        }
        if self.rings == 0 {
            self.ready.fill([0.0; 2]);
            self.over.fill([0.0; 2]);
            return;
        }
        self.rings -= 1;
        // Left as the real part and right as the other: one way back for both.
        let mut sum: [Wave; 2] = [[[0.0; 2]; WIDE]; 2];
        for (ear, sum) in sum.iter_mut().enumerate() {
            for (i, wall) in self.tail[ear].iter().enumerate() {
                let past = &self.past[ear][(self.newest + i) % parts];
                for ((s, &a), &b) in sum.iter_mut().zip(past).zip(wall) {
                    let t = times(a, b);
                    s[0] += t[0];
                    s[1] += t[1];
                }
            }
        }
        let mut both: Wave = std::array::from_fn(|i| [sum[0][i][0] - sum[1][i][1], sum[0][i][1] + sum[1][i][0]]);
        fourier(&mut both, &self.turns, true);
        for i in 0..PART {
            self.ready[i] = [both[i][0] + self.over[i][0], both[i][1] + self.over[i][1]];
            self.over[i] = both[PART + i];
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (a.as_chunks::<8>().0, b.as_chunks::<8>().0);
    let mut sum = [0.0f32; 8];
    for (a, b) in a.iter().zip(b) {
        for i in 0..8 {
            sum[i] += a[i] * b[i];
        }
    }
    sum.iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The room in parts is the room itself.
    #[test]
    fn a_knock_comes_back_as_the_walls() {
        let mut room = Room::new();
        let wall = |room: &Room, ear: usize, i: usize| -> f32 {
            if i < PART {
                return room.head[ear][PART - 1 - i];
            }
            let mut x = room.tail[ear][i / PART - 1];
            fourier(&mut x, &room.turns, true);
            x[i % PART][0]
        };
        // Somewhere in the middle of a part.
        for _ in 0..100 {
            assert_eq!(room.next([0.0; 2]), [0.0; 2]);
        }
        let out: Vec<[f32; 2]> = (0..12_000).map(|i| room.next([if i == 0 { 1.0 } else { 0.0 }, if i == 0 { 0.5 } else { 0.0 }])).collect();
        for i in [0, 1, 100, 255, 256, 257, 700, 5_000, 11_999] {
            assert!((out[i][0] - wall(&room, 0, i)).abs() < 1e-5, "{i}: {} {}", out[i][0], wall(&room, 0, i));
            assert!((out[i][1] - 0.5 * wall(&room, 1, i)).abs() < 1e-5, "{i}");
        }
    }

    #[test]
    fn it_never_goes_over_and_falls_silent() {
        let mut desk = Desk::default();
        desk.volume(3.0);
        let wave = Arc::new((0..20_000).map(|i| (i as f32 * 0.03).sin()).collect::<Vec<f32>>());
        for i in 0..100 {
            desk.play(wave.clone(), i * 50, Play { gain: 1.0, rate: 1.0, pan: 0.2, room: 0.7 });
        }
        let mut out = vec![0.0; 4 * RATE as usize];
        desk.render(&mut out);
        assert!(out.iter().all(|s| s.abs() < 0.9) && desk.idle());
        assert!(out[3 * RATE as usize..].iter().all(|s| s.abs() < 1e-4));
    }
}

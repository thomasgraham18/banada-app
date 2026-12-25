//! Playing with your chips: one clatter for each thing you do with them, made
//! when it happens from the chip recordings (`assets/sounds/cards`), so that it
//! is never twice the same and follows how many chips there were, how hard and
//! how fast. The recordings themselves and the table's other sounds are as they
//! were; `card_sounds` plays what is made here, under the same setting.

use std::{cell::RefCell, sync::OnceLock};

use super::{card_sounds::decode, sound::Song};

/// What you did with them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handling {
    /// Picked some up.
    Pick,
    /// Put them down, or tidied them.
    Stack,
    /// Flipped or threw them.
    Toss,
    /// Hit one that was in the air: `count` is how many times in a row.
    Hit,
    /// Knocked a pile over.
    Spill,
    /// One landed.
    Land,
}

const RATE: u32 = 44_100;

macro_rules! clips {
    ($($name:literal),*) => { [$(include_bytes!(concat!("../../../assets/sounds/cards/", $name, ".ogg")) as &[u8]),*] };
}

/// Lays 0 to 2, collisions 3 and 4, landings 5 to 7, a handful 8.
const LAY: std::ops::Range<usize> = 0..3;
const COLLIDE: std::ops::Range<usize> = 3..5;
const LAND: std::ops::Range<usize> = 5..8;
const HANDFUL: std::ops::Range<usize> = 8..9;

fn clips() -> &'static [Vec<i16>] {
    static CLIPS: OnceLock<Vec<Vec<i16>>> = OnceLock::new();
    CLIPS.get_or_init(|| {
        clips!("chip-lay-1", "chip-lay-2", "chip-lay-3", "chips-collide-1", "chips-collide-2", "chips-land-1", "chips-land-2", "chips-land-3", "chips-handle-5")
            .iter()
            .map(|bytes| decode(bytes).map_or_else(Vec::new, |s| s.pcm))
            .collect()
    })
}

#[derive(Default)]
struct Waiting {
    list: Vec<(Handling, usize, f32)>,
}

thread_local! {
    static WAITING: RefCell<Waiting> = RefCell::default();
}

/// You did something with `count` chips, `force` 0 (gently) to 1.
pub fn handled(what: Handling, count: usize, force: f32) {
    WAITING.with_borrow_mut(|w| {
        // A frame's worth: more at once would only be noise.
        if w.list.len() < 4 && !w.list.iter().any(|e| e.0 == what) {
            w.list.push((what, count, force.clamp(0.0, 1.0)));
        }
    });
}

pub(super) fn take() -> Vec<(Handling, usize, f32)> {
    WAITING.with_borrow_mut(|w| std::mem::take(&mut w.list))
}

/// Makes the sounds; remembers enough not to repeat itself.
pub(super) struct Maker {
    seed: u32,
    last: usize,
}

impl Default for Maker {
    fn default() -> Self {
        Maker { seed: 0x9e37_79b9, last: usize::MAX }
    }
}

impl Maker {
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    fn pick(&mut self, from: std::ops::Range<usize>) -> usize {
        let n = from.len();
        let mut which = from.start + (self.chance() * n as f32) as usize % n;
        if which == self.last && n > 1 {
            which = from.start + (which - from.start + 1) % n;
        }
        self.last = which;
        which
    }

    /// The sound of it, `gain` being the table's chip volume.
    pub(super) fn make(&mut self, what: Handling, count: usize, force: f32, gain: f32) -> Song {
        // Each a clip, how fast it is played, how loud, and how long after.
        let mut layers: Vec<(usize, f32, f32, f32)> = Vec::new();
        let many = count.max(1);
        let hard = 0.55 + 0.45 * force;
        match what {
            Handling::Pick => {
                for i in 0..many.min(3) {
                    layers.push((self.pick(LAY), 1.18 + 0.12 * self.chance(), 0.45 * 0.6f32.powi(i as i32), 0.022 * i as f32));
                }
            }
            Handling::Stack => {
                // One click a chip, up to a handful, quicker when put down hard.
                let gap = 0.030 - 0.014 * force;
                for i in 0..many.min(7) {
                    let late = gap * i as f32 + 0.008 * self.chance();
                    layers.push((self.pick(LAY), 0.92 + 0.16 * self.chance(), hard * 0.82f32.powi(i as i32), late));
                }
                if many >= 6 {
                    layers.push((self.pick(LAND), 0.9, 0.5 * hard, gap * 2.0));
                }
            }
            Handling::Toss => {
                for i in 0..many.min(3) {
                    layers.push((self.pick(LAY), 1.22 + 0.14 * force + 0.05 * self.chance(), 0.55 * hard * 0.7f32.powi(i as i32), 0.035 * i as f32));
                }
            }
            Handling::Hit => {
                // A little brighter with every hit in a row.
                let up = 1.0 + 0.028 * many.min(12) as f32;
                layers.push((self.pick(LAY), up * (0.98 + 0.04 * self.chance()), hard, 0.0));
            }
            Handling::Spill => {
                let n = (2 + many / 2).min(11);
                let long = 0.14 + 0.2 * force;
                for i in 0..n {
                    let from = if i % 3 == 0 { COLLIDE } else { LAY };
                    let late = long * (i as f32 / n as f32).powf(1.3) + 0.02 * self.chance();
                    let loud = hard * (1.0 - 0.6 * i as f32 / n as f32);
                    layers.push((self.pick(from), 0.86 + 0.3 * self.chance(), loud * 0.7, late));
                }
                if many >= 8 {
                    layers.push((self.pick(HANDFUL), 0.95 + 0.1 * self.chance(), 0.45 * hard, 0.03));
                }
            }
            Handling::Land => {
                layers.push((self.pick(LAND), 0.9 + 0.22 * self.chance(), 0.35 + 0.65 * force, 0.0));
            }
        }
        let mut mix: Vec<f32> = Vec::new();
        for (clip, speed, loud, late) in layers {
            let pcm = &clips()[clip];
            if pcm.len() < 2 {
                continue;
            }
            // Never quite the same loudness twice.
            let loud = loud * (0.88 + 0.24 * self.chance());
            let start = (late * RATE as f32) as usize;
            let long = ((pcm.len() - 1) as f32 / speed) as usize;
            if mix.len() < start + long {
                mix.resize(start + long, 0.0);
            }
            for i in 0..long {
                let at = i as f32 * speed;
                let (n, t) = (at as usize, at.fract());
                let next = pcm.get(n + 1).copied().unwrap_or(0);
                mix[start + i] += (f32::from(pcm[n]) * (1.0 - t) + f32::from(next) * t) * loud;
            }
        }
        // Many at once are turned down together, never clipped.
        let peak = mix.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let fit = gain * (f32::from(i16::MAX) / peak.max(1.0)).min(1.0);
        Song { pcm: mix.iter().map(|s| (s * fit) as i16).collect(), rate: RATE, channels: 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_how_many_and_how_hard_and_never_repeats() {
        let mut m = Maker::default();
        let loud = |s: &Song| s.pcm.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
        let one = m.make(Handling::Stack, 1, 0.5, 0.4);
        let many = m.make(Handling::Stack, 7, 0.5, 0.4);
        assert!(many.pcm.len() > one.pcm.len() && loud(&many) > loud(&one));
        let soft = m.make(Handling::Land, 1, 0.0, 0.4);
        let hard = m.make(Handling::Land, 1, 1.0, 0.4);
        assert!(loud(&hard) > loud(&soft));
        assert_ne!(m.make(Handling::Hit, 1, 0.5, 0.4).pcm, m.make(Handling::Hit, 1, 0.5, 0.4).pcm);
        for what in [Handling::Pick, Handling::Stack, Handling::Toss, Handling::Hit, Handling::Spill, Handling::Land] {
            let s = m.make(what, 40, 1.0, 1.0);
            assert!(!s.pcm.is_empty() && s.seconds() < 1.2, "{what:?} {}", s.seconds());
        }
    }
}

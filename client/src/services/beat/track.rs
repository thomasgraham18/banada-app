//! Finding the beat in sound: how sharply it gets louder, hundred times a
//! second, low notes counting most; the spacing that repeats best over the
//! last seconds is the tempo, and the strongest moments at that spacing are
//! the beats. Plain arithmetic on numbers, no Windows.

use std::collections::VecDeque;

/// Samples in one step of loudness.
const HOP: usize = 512;
/// How much is looked back on, and how much it takes to say anything.
const KEEP: f64 = 8.0;
const ENOUGH: f64 = 4.0;
/// How often the beat is worked out again.
const EVERY: f64 = 0.5;
/// The tempos it looks for, in beats a minute.
const SLOWEST: f64 = 70.0;
const FASTEST: f64 = 180.0;
/// Faster than this is danced at half.
const TOO_FAST: f64 = 150.0;
/// How alike the sound must be to itself one beat later (1: the same) for
/// that to be a beat.
const CLEAR: f64 = 0.15;

#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub bpm: f64,
    /// Seconds since the last beat.
    pub ago: f64,
}

pub struct Tracker {
    rate: f64,
    /// The low notes, and the sample before (for the high ones).
    low: f32,
    before: f32,
    lows: f32,
    highs: f32,
    filled: usize,
    last: [f32; 2],
    onsets: VecDeque<f32>,
    since: f64,
}

impl Tracker {
    pub fn new(rate: u32) -> Self {
        Tracker { rate: f64::from(rate), low: 0.0, before: 0.0, lows: 0.0, highs: 0.0, filled: 0, last: [0.0; 2], onsets: VecDeque::new(), since: 0.0 }
    }

    fn steps(&self, seconds: f64) -> usize {
        (seconds * self.rate / HOP as f64) as usize
    }

    /// One channel of sound. `Some` when the beat was worked out again;
    /// `Some(None)`: there is none to hear.
    pub fn hear(&mut self, samples: &[f32]) -> Option<Option<Found>> {
        let mut out = None;
        // About 150 Hz: the kick and the bass.
        let k = (std::f64::consts::TAU * 150.0 / self.rate).min(1.0) as f32;
        for &s in samples {
            self.low += k * (s - self.low);
            self.lows += self.low * self.low;
            let high = s - self.before;
            self.before = s;
            self.highs += high * high;
            self.filled += 1;
            if self.filled < HOP {
                continue;
            }
            let now = [self.lows, self.highs].map(|v| (1.0 + 1000.0 * v / HOP as f32).ln());
            let rise = 2.0 * (now[0] - self.last[0]).max(0.0) + (now[1] - self.last[1]).max(0.0);
            self.last = now;
            (self.lows, self.highs, self.filled) = (0.0, 0.0, 0);
            self.onsets.push_back(rise);
            while self.onsets.len() > self.steps(KEEP) {
                self.onsets.pop_front();
            }
            self.since += HOP as f64 / self.rate;
            if self.since >= EVERY && self.onsets.len() >= self.steps(ENOUGH) {
                self.since = 0.0;
                out = Some(self.find());
            }
        }
        out
    }

    fn find(&self) -> Option<Found> {
        let a = self.onsets.make_contiguous_copy();
        let mean = a.iter().sum::<f32>() / a.len() as f32;
        // Quiet, or one even noise: nothing rises.
        if mean < 1e-3 {
            return None;
        }
        let a: Vec<f64> = a.iter().map(|v| f64::from(v - mean)).collect();
        let step = HOP as f64 / self.rate;
        let like = |lag: usize| a[lag..].iter().zip(&a).map(|(x, y)| x * y).sum::<f64>() / (a.len() - lag) as f64;
        let (from, to) = ((60.0 / FASTEST / step).floor() as usize, (60.0 / SLOWEST / step).ceil() as usize);
        let all: Vec<f64> = (from..=to).map(like).collect();
        // Among equals, the one nearest a walking-to-dancing pace.
        let weighed = |i: usize| {
            let bpm = 60.0 / ((from + i) as f64 * step);
            all[i] * (-0.5 * ((bpm / 120.0).log2() / 0.9).powi(2)).exp()
        };
        let best = (1..all.len() - 1).max_by(|&i, &j| weighed(i).total_cmp(&weighed(j)))?;
        if all[best] < CLEAR * like(0) {
            return None;
        }
        // The spacing between two steps, from the three round the top; then
        // finer over several beats in one go.
        let top = |lag: usize, at: [f64; 3]| {
            let bend = at[0] - 2.0 * at[1] + at[2];
            lag as f64 + if bend < 0.0 { (0.5 * (at[0] - at[2]) / bend).clamp(-0.5, 0.5) } else { 0.0 }
        };
        let mut period = top(from + best, [all[best - 1], all[best], all[best + 1]]);
        for beats in [4usize, 8] {
            let near = (period * beats as f64).round() as usize;
            if near + 3 >= a.len() * 3 / 4 {
                break;
            }
            let lag = (near - 2..=near + 2).max_by(|&i, &j| like(i).total_cmp(&like(j)))?;
            period = top(lag, [like(lag - 1), like(lag), like(lag + 1)]) / beats as f64;
        }
        // Where the beats fall: the offset from now whose moments are loudest,
        // the newest counting most.
        let strength = |back: f64| {
            let (mut sum, mut weight, mut n) = (0.0, 1.0, 0);
            loop {
                let at = a.len() as f64 - 1.0 - back - f64::from(n) * period;
                if at < 0.0 {
                    return sum;
                }
                let (i, f) = (at as usize, at.fract());
                sum += weight * (a[i] * (1.0 - f) + a.get(i + 1).copied().unwrap_or(0.0) * f);
                weight *= 0.9;
                n += 1;
            }
        };
        let back = (0..(period * 4.0) as usize).map(|i| i as f64 / 4.0).max_by(|&x, &y| strength(x).total_cmp(&strength(y)))?;
        let mut bpm = 60.0 / (period * step);
        if bpm > TOO_FAST {
            bpm /= 2.0;
        }
        // A step's loudness is that of its middle.
        Some(Found { bpm, ago: (back + 0.5) * step + self.filled as f64 / self.rate })
    }
}

trait Copied {
    fn make_contiguous_copy(&self) -> Vec<f32>;
}

impl Copied for VecDeque<f32> {
    fn make_contiguous_copy(&self) -> Vec<f32> {
        self.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A kick on every beat, hats between them and a little noise under it.
    fn song(bpm: f64, seconds: f64) -> Vec<f32> {
        let mut seed = 1u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as f32 / 32_768.0 - 1.0
        };
        let beat = 60.0 / bpm;
        (0..(seconds * f64::from(RATE)) as usize)
            .map(|n| {
                let t = n as f64 / f64::from(RATE);
                let (kick, hat) = ((t % beat) as f32, ((t + beat / 2.0) % beat) as f32);
                0.8 * (std::f32::consts::TAU * 60.0 * kick).sin() * (-kick / 0.08).exp() + 0.15 * noise() * (-hat / 0.02).exp() + 0.01 * noise()
            })
            .collect()
    }

    fn heard(bpm: f64, seconds: f64) -> Option<Found> {
        let mut tracker = Tracker::new(RATE);
        song(bpm, seconds).chunks(480).filter_map(|c| tracker.hear(c)).last().flatten()
    }

    #[test]
    fn it_finds_the_tempo_and_where_the_beats_fall() {
        for bpm in [90.0, 116.0, 128.0, 140.0] {
            let seconds = 12.0;
            let found = heard(bpm, seconds).expect("a beat");
            assert!((found.bpm - bpm).abs() < 1.0, "{bpm}: {found:?}");
            // The last answer may be up to half a second old.
            let mut tracker = Tracker::new(RATE);
            let mut at = 0.0;
            let mut off = f64::MAX;
            for chunk in song(bpm, seconds).chunks(480) {
                at += chunk.len() as f64 / f64::from(RATE);
                if let Some(Some(f)) = tracker.hear(chunk) {
                    let beat = 60.0 / bpm;
                    let fell = (at - f.ago).rem_euclid(beat);
                    off = fell.min(beat - fell);
                }
            }
            assert!(off < 0.04, "{bpm}: {off}");
        }
    }

    #[test]
    fn a_fast_one_is_danced_at_half() {
        assert!((heard(174.0, 12.0).unwrap().bpm - 87.0).abs() < 1.0);
    }

    #[test]
    fn silence_and_hiss_have_no_beat() {
        let mut tracker = Tracker::new(RATE);
        assert!(vec![0.0; RATE as usize * 8].chunks(480).filter_map(|c| tracker.hear(c)).all(|f| f.is_none()));
        let mut seed = 7u32;
        let hiss: Vec<f32> = (0..RATE * 10)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (seed >> 16) as f32 / 65_536.0 - 0.5
            })
            .collect();
        let mut tracker = Tracker::new(RATE);
        let answers: Vec<_> = hiss.chunks(480).filter_map(|c| tracker.hear(c)).collect();
        assert!(answers.iter().filter(|f| f.is_some()).count() <= answers.len() / 4);
    }
}

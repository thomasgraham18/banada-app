//! A knock on the felt: the keyboard's heavy thock, a little dry wood under
//! it and a soft, dull pat of cloth, all through the cloth. Made from sums, no
//! recording. It is take "thock-felt-2" that the owner approved ("Thok2 is
//! perfect"): change nothing by eye, its numbers are what they heard.

use std::f32::consts::TAU;

use super::thock::{self, Key, KEYS, RATE};

/// The keyboard's key, heavier, and it never comes back up.
const KEY: Key = Key {
    switch: (0.56, 0.75),
    body: (86.0, 1.0, 0.052, 0.35),
    case: &[(165.0, 0.6, 0.026), (310.0, 0.45, 0.016), (620.0, 0.22, 0.007)],
    top: 2600.0,
    up: (0.08, 0.0),
};
/// How loud a single knock is at the usual notch: about as the take was mixed.
const LOUD: f32 = 0.519;
/// Knocks closer together than this are softer, down to `SOFTEST`, so that a
/// fast run never adds up to more than one knock. No build-up: the owner found
/// the old one far too loud.
const APART: f64 = 0.55;
const SOFTEST: f32 = 0.48;
/// Right behind a full knock the next are softer still, or the two would add
/// up to more than one.
const BEHIND: (f64, f32) = (0.4, 0.28);
/// Half steps for each part of the table, left to right.
const SCALE: [i32; 9] = [0, 2, 4, 7, 9, 12, 14, 16, 19];
/// The wood's notes: hertz, loudness, how long.
const WOOD: [(f32, f32, f32); 4] = [(172.0, 0.90, 0.019), (300.0, 0.80, 0.016), (505.0, 0.45, 0.010), (850.0, 0.16, 0.005)];

struct Dice(u32);

impl Dice {
    /// 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Within `by` of 1.
    fn about(&mut self, by: f32) -> f32 {
        1.0 + (self.roll() * 2.0 - 1.0) * by
    }
}

fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

fn seconds(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// The loudest sample as 1.
fn evened(mut wave: Vec<f32>) -> Vec<f32> {
    let top = wave.iter().fold(1e-9f32, |m, s| m.max(s.abs()));
    wave.iter_mut().for_each(|s| *s /= top);
    wave
}

/// The highs above about `top` hertz go, twice over.
fn soften(wave: &mut [f32], top: f32) {
    let keep = 1.0 - (-TAU * top / RATE as f32).exp();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for s in wave {
        a += (*s - a) * keep;
        b += (a - b) * keep;
        *s = b;
    }
}

/// In place, `re` and `im` of a length that is a power of two.
fn fft(re: &mut [f32], im: &mut [f32], back: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let turn = if back { TAU } else { -TAU } / len as f32;
        for from in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (sin, cos) = (turn * k as f32).sin_cos();
                let (a, b) = (from + k, from + k + len / 2);
                let (r, i) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                (re[a], im[a]) = (re[a] + r, im[a] + i);
            }
        }
        len <<= 1;
    }
}

/// `count` samples of noise between `low` and `high` hertz, the loudest 1.
fn band(dice: &mut Dice, count: usize, low: f32, high: f32) -> Vec<f32> {
    let n = count.next_power_of_two();
    let mut re: Vec<f32> = (0..n).map(|_| dice.roll() * 2.0 - 1.0).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im, false);
    for i in 0..n {
        let f = (i.min(n - i) as f32 * RATE as f32 / n as f32).max(1.0);
        let keep = 1.0 / (1.0 + (low / f).powi(4)) / (1.0 + (f / high).powi(4));
        re[i] *= keep;
        im[i] *= keep;
    }
    fft(&mut re, &mut im, true);
    re.truncate(count);
    evened(re)
}

/// Dry wood and a knuckle on it.
fn wood(dice: &mut Dice, step: usize, near: bool) -> Vec<f32> {
    // Only a hint of each part's note.
    let pitch = 2f32.powf(SCALE[step] as f32 / 48.0) * if near { 0.9 } else { 1.0 };
    let mut out = vec![0.0f32; samples(0.18)];
    for (f, loud, long) in WOOD {
        let (loud, hertz, phase, long) = (loud * dice.about(0.12), f * pitch * dice.about(0.025), (dice.roll() - 0.5) * 0.6, long * dice.about(0.12));
        for (i, s) in out.iter_mut().enumerate() {
            let t = seconds(i);
            *s += loud * (TAU * hertz * t + phase).sin() * (-t / long).exp();
        }
    }
    let loud = 0.65 * dice.about(0.15);
    let high = 1900.0 * dice.about(0.1);
    for (i, (s, n)) in out.iter_mut().zip(band(dice, samples(0.02), 350.0, high)).enumerate() {
        *s += loud * n * (-seconds(i) / 0.0038).exp();
    }
    // The weight under it is noise, so that it is no drum's note.
    let loud = 1.05 * dice.about(0.1);
    for (i, (s, n)) in out.iter_mut().zip(band(dice, samples(0.07), 55.0, 190.0)).enumerate() {
        *s += loud * n * (-seconds(i) / 0.012).exp();
    }
    soften(&mut out, 1500.0);
    let long = out.len();
    for (i, s) in out.iter_mut().enumerate() {
        let fade = (seconds(i) / 0.0028).min(1.0) * ((long - 1 - i) as f32 / 600.0).min(1.0);
        *s = (*s * fade * 1.3).tanh() * 0.4;
    }
    out
}

/// The cloth taking the knuckle: a soft, dull pat with no edge.
fn pat(dice: &mut Dice) -> Vec<f32> {
    let high = 1100.0 * dice.about(0.1);
    let mut out = band(dice, samples(0.09), 160.0, high);
    for (i, s) in out.iter_mut().enumerate() {
        let t = seconds(i);
        *s *= (t / 0.004).min(1.0) * (-t / 0.014).exp();
    }
    evened(out)
}

/// How hard a knock sounds `gap` seconds after the one before, and `since` the
/// last full one (1 and under).
pub fn soft(gap: f64, since: f64) -> f32 {
    if gap >= APART {
        1.0
    } else if since < BEHIND.0 {
        BEHIND.1
    } else {
        ((gap / APART) as f32).max(0.0).sqrt().max(SOFTEST)
    }
}

/// One knock on part `step` (0 to 8, left to right) of the table, the near
/// half deeper, at the usual notch. `turn` counts the knocks: no two alike.
pub fn knock(step: usize, near: bool, turn: u32) -> Vec<f32> {
    let step = step.min(SCALE.len() - 1);
    let mut dice = Dice(turn.wrapping_mul(2_654_435_761) ^ 0x5eed);
    let lift = 2f32.powf(SCALE[step] as f32 / 24.0) * if near { 0.84 } else { 1.0 };
    // One of the four keys, never the same twice running.
    let key = evened(thock::press(&KEY, turn as usize % KEYS, lift, 1.2));
    let wood = evened(wood(&mut dice, step, near));
    let pat = pat(&mut dice);
    let mut out = vec![0.0f32; key.len().max(wood.len())];
    for (part, share) in [(&key, 1.5), (&wood, 0.22), (&pat, 0.6)] {
        out.iter_mut().zip(part).for_each(|(o, s)| *o += s * share);
    }
    soften(&mut out, 1500.0);
    let long = out.len();
    for (i, s) in out.iter_mut().enumerate() {
        *s *= 0.4 * LOUD * ((long - 1 - i) as f32 / 600.0).min(1.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knock_is_low_short_never_clips_and_never_twice_the_same() {
        // The loudest notch is under twice the usual one.
        for (step, near) in [(0, true), (4, false), (8, false)] {
            for turn in 0..8 {
                let k = knock(step, near, turn);
                assert!(k.len() < samples(0.6));
                let peak = k.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                assert!(peak > 0.1 && peak * 1.8 < 0.95, "{peak}");
                assert!(k[0].abs() < 0.01 && k[k.len() - 1].abs() < 0.001, "no click at either end");
                let power = |part: &[f32]| part.iter().map(|s| s * s).sum::<f32>();
                assert!(power(&k[samples(0.1)..]) < power(&k) * 0.1, "it dies away");
                // No sharp edge: neighbours are close together.
                let jumps: f32 = k.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
                assert!(jumps < power(&k) * 0.02, "{}", jumps / power(&k));
            }
        }
        assert_ne!(knock(3, true, 1), knock(3, true, 2));
    }
}

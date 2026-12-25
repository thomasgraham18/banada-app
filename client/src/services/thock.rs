//! Keyboard keys made from nothing but sums: no recording, so nobody's licence.
//! The buttons' tap (`clicks`) and Plinko's falling chips are both pressed
//! here. A press is four things: the switch itself (`switch`), slowed down; a
//! low body; the case humming round it; and the key coming back up.

use std::f32::consts::TAU;

pub const RATE: u32 = 44_100;
/// How many keys there are side by side, each a little different.
pub const KEYS: usize = 4;

/// How a key sounds. Pitches in Hz, times in seconds.
pub struct Key {
    /// How fast the switch is played (under 1: heavier), and how loud.
    pub switch: (f32, f32),
    /// Pitch, loudness, how long, and how far above its pitch it starts.
    pub body: (f32, f32, f32, f32),
    /// The case's own notes: pitch, loudness, how long.
    pub case: &'static [(f32, f32, f32)],
    /// Where the highs end.
    pub top: f32,
    /// When it comes back up, and how loud.
    pub up: (f32, f32),
}

/// "Big thock", Plinko's.
pub const BIG: Key = Key {
    switch: (0.72, 0.8),
    body: (110.0, 0.7, 0.042, 1.1),
    case: &[(215.0, 0.5, 0.022), (410.0, 0.5, 0.013), (820.0, 0.4, 0.006), (1450.0, 0.24, 0.0035)],
    top: 4200.0,
    up: (0.082, 0.16),
};
/// The same key for buttons: lighter, shorter, drier.
pub const SMALL: Key = Key {
    switch: (0.94, 0.8),
    body: (128.0, 0.34, 0.02, 0.8),
    case: &[(250.0, 0.3, 0.014), (470.0, 0.26, 0.008), (930.0, 0.16, 0.004)],
    top: 3600.0,
    up: (0.062, 0.1),
};

/// Small dice of its own, so that a key sounds the same every time.
struct Dice(u32);

impl Dice {
    /// 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    /// -1 to 1.
    fn hiss(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
}

fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32).ceil() as usize
}

fn at(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// The switch alone: the cap touches, 5 ms later it lands on the plate, and
/// the case hums at about 200 Hz.
fn switch(which: usize) -> Vec<f32> {
    const MODES: [(f32, f32, f32); 6] = [(1.0, 1.0, 0.019), (2.04, 0.42, 0.013), (4.3, 0.11, 0.007), (6.4, 0.085, 0.0045), (8.9, 0.05, 0.003), (13.2, 0.035, 0.002)];
    let base = [206.0, 202.0, 193.0, 189.0][which % KEYS];
    let mut dice = Dice(7919 * (which as u32 + 3));
    let mut out = vec![0.0f32; samples(0.14)];
    let late = 0.0045 + dice.roll() * 0.002;
    for (from, loud) in [(0.0, 0.62), (late, 1.0)] {
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for (i, out) in out[samples(from)..].iter_mut().enumerate() {
            let t = at(i);
            let hiss = dice.hiss();
            a += (hiss - a) * 0.3;
            b += (a - b) * 0.3;
            let mut x = b * 1.5 * (-t / 0.0035).exp() + (hiss - a) * 0.02 * (-t / 0.0012).exp();
            for (times, l, long) in MODES {
                x += (TAU * base * times * (1.0 + 0.12 * (-t / 0.004).exp()) * t).sin() * l * (-t / long).exp();
            }
            *out += x * loud * (t / 0.0004).min(1.0);
        }
    }
    let mut a = 0.0f32;
    for (i, out) in out[samples(0.078)..].iter_mut().enumerate() {
        let t = at(i);
        a += (dice.hiss() - a) * 0.35;
        *out += a * 0.16 * (-t / 0.004).exp() + (TAU * base * 1.5 * t).sin() * 0.15 * (-t / 0.009).exp();
    }
    level_off(&mut out, 0.65, 300);
    out
}

/// The loudest moment at `peak`, and the last `tail` samples faded out.
fn level_off(wave: &mut [f32], peak: f32, tail: usize) {
    let top = wave.iter().fold(1e-6f32, |m, s| m.max(s.abs()));
    let long = wave.len();
    for (i, s) in wave.iter_mut().enumerate() {
        *s *= peak / top * ((long - i) as f32 / tail as f32).min(1.0);
    }
}

/// One press of key `which` (0 to `KEYS`), from -0.9 to 0.9. `lift` moves it
/// all up a little; `weight` over 1 makes it last longer and sit lower.
pub fn press(key: &Key, which: usize, lift: f32, weight: f32) -> Vec<f32> {
    let switch = switch(which);
    let mut dice = Dice(104_729 * (which as u32 + 1) + (weight * 100.0) as u32);
    let mut out = vec![0.0f32; samples(0.42 * weight)];
    for (from, loud, up) in [(0.0, 1.0, 1.0), (key.up.0 * weight, key.up.1, 1.35)] {
        let out = &mut out[samples(from)..];
        let pace = key.switch.0 * lift * up / weight.sqrt();
        let (pitch, body, long, glide) = key.body;
        let mut turn = 0.0f32;
        for (i, out) in out.iter_mut().enumerate() {
            let (t, p) = (at(i), i as f32 * pace);
            if t < 0.075 {
                if let [a, b] = switch.get(p as usize..p as usize + 2).unwrap_or(&[0.0, 0.0]) {
                    *out += (a + (b - a) * p.fract()) * key.switch.1 * loud * ((0.075 - t) / 0.03).min(1.0);
                }
            }
            turn += pitch * lift * up / weight.powf(0.4) * (1.0 + glide * (-t / 0.009).exp()) / RATE as f32;
            *out += (turn * TAU).sin() * body * loud * (-t / long / weight).exp();
        }
        // A knock of noise let loose in a small box, for each of its notes.
        for &(pitch, note, long) in key.case {
            let about = 1.0 + (dice.roll() - 0.5) * 0.05;
            let turn = TAU * pitch * lift * up * about / weight.powf(0.3) / RATE as f32;
            let keep = (-1.0 / (RATE as f32 * long * weight)).exp();
            let (mut a, mut b) = (0.0f32, 0.0f32);
            let mut hum: Vec<f32> = (0..out.len())
                .map(|i| {
                    let t = at(i);
                    let knock = if t < 0.006 { dice.hiss() * (1.0 - t / 0.006) * 0.35 + if t < 0.0008 { 0.4 } else { 0.0 } } else { 0.0 };
                    let y = knock + 2.0 * keep * turn.cos() * a - keep * keep * b;
                    (a, b) = (y, a);
                    y
                })
                .collect();
            level_off(&mut hum, note * loud, 1);
            out.iter_mut().zip(hum).for_each(|(o, h)| *o += h);
        }
    }
    // The highs go, twice over, and the start is a curve, not an edge.
    let keep = 1.0 - (-TAU * key.top / RATE as f32).exp();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for (i, s) in out.iter_mut().enumerate() {
        a += (*s - a) * keep;
        b += (a - b) * keep;
        let t = at(i);
        *s = (b * 1.1).tanh() * if t < 0.0012 { 0.5 - 0.5 * (t / 0.0012 * TAU / 2.0).cos() } else { 1.0 };
    }
    level_off(&mut out, 0.9, 400);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_low_short_and_not_alike() {
        for key in [&BIG, &SMALL] {
            let takes: Vec<Vec<f32>> = (0..KEYS).map(|k| press(key, k, 1.0, 1.0)).collect();
            for take in &takes {
                let loudest = take.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                assert!((0.85..=0.91).contains(&loudest), "{loudest}");
                // Most of it is over within a tenth of a second.
                let power = |part: &[f32]| part.iter().map(|s| s * s).sum::<f32>();
                assert!(power(&take[samples(0.1)..]) < power(take) * 0.08);
                // No hiss: neighbours are close together.
                let jumps: f32 = take.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
                assert!(jumps < power(take) * 0.02, "{}", jumps / power(take));
            }
            assert!(takes.windows(2).all(|w| w[0] != w[1]));
        }
    }

    /// `BANADA_THOCK=<folder> cargo test -p client thock -- --ignored`
    #[test]
    #[ignore = "writes files to listen to"]
    fn write_them_down() {
        let folder = std::path::PathBuf::from(std::env::var("BANADA_THOCK").unwrap());
        for (name, key) in [("big", &BIG), ("small", &SMALL)] {
            for k in 0..KEYS {
                let pcm: Vec<i16> = press(key, k, 1.0, 1.0).into_iter().map(|s| (s * 32_767.0) as i16).collect();
                std::fs::write(folder.join(format!("{name}-{}.wav", k + 1)), crate::services::sound::wav(&pcm)).unwrap();
            }
        }
    }
}

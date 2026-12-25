//! How loud something is to the ear: ITU-R BS.1770, as broadcasters measure.
//! Everything is in dB under full scale.

use super::super::tape::RATE;

pub type Frames = Vec<[f32; 2]>;

pub fn db(level: f64) -> f64 {
    20.0 * level.max(1e-6).log10()
}

/// The loudest single sample.
pub fn peak(sound: &[[f32; 2]]) -> f64 {
    db(f64::from(sound.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()))))
}

/// A two-pole filter: what goes in counts `b`, what came out `a`.
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    last: [f64; 4],
}

impl Filter {
    fn next(&mut self, x: f64) -> f64 {
        let [x1, x2, y1, y2] = self.last;
        let y = self.b[0] * x + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
        self.last = [x, x1, y, y1];
        y
    }
}

/// The standard's two filters: what the head adds up high, and the lows the
/// ear hardly hears.
fn ear() -> [Filter; 2] {
    let (f, gain, q) = (1_681.974_450_955_533, 3.999_843_853_973_347, 0.707_175_236_955_419_6);
    let k = (std::f64::consts::PI * f / f64::from(RATE)).tan();
    let high = 10f64.powf(gain / 20.0);
    let band = high.powf(0.499_666_774_154_541_6);
    let whole = 1.0 + k / q + k * k;
    let shelf = Filter {
        b: [(high + band * k / q + k * k) / whole, 2.0 * (k * k - high) / whole, (high - band * k / q + k * k) / whole],
        a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / q + k * k) / whole],
        last: [0.0; 4],
    };
    let (f, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let k = (std::f64::consts::PI * f / f64::from(RATE)).tan();
    let whole = 1.0 + k / q + k * k;
    let cut = Filter { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / q + k * k) / whole], last: [0.0; 4] };
    [shelf, cut]
}

/// The loudness of each 0.4 s, ten a second. A shorter sound counts as if
/// silence lay round it.
fn moments(sound: &[[f32; 2]]) -> Vec<f64> {
    let step = RATE as usize / 10;
    let mut sides = [ear(), ear()];
    let mut tenths = vec![0.0f64; sound.len() / step + 5];
    for (i, frame) in sound.iter().enumerate() {
        for (side, s) in sides.iter_mut().zip(frame) {
            let [shelf, cut] = side;
            tenths[i / step] += cut.next(shelf.next(f64::from(*s))).powi(2);
        }
    }
    let whole = (4 * step) as f64;
    (0..tenths.len()).map(|i| tenths[i.saturating_sub(3)..=i].iter().sum::<f64>() / whole).collect()
}

fn loudness(power: f64) -> f64 {
    -0.691 + 10.0 * power.max(1e-12).log10()
}

/// The loudest 0.4 s.
pub fn loudest(sound: &[[f32; 2]]) -> f64 {
    loudness(moments(sound).into_iter().fold(0.0, f64::max))
}

/// The whole of it, its pauses left out: for a second or more.
pub fn overall(sound: &[[f32; 2]]) -> f64 {
    let mean = |m: &[f64]| m.iter().sum::<f64>() / m.len().max(1) as f64;
    let whole = sound.len() / (RATE as usize / 10);
    let heard: Vec<f64> = moments(sound).into_iter().take(whole).skip(3).filter(|&p| loudness(p) > -70.0).collect();
    let under = mean(&heard) / 10.0;
    loudness(mean(&heard.into_iter().filter(|&p| p > under).collect::<Vec<_>>()))
}

/// How much louder the loudest moment is than the 0.4 s before it at most, in
/// dB: how sudden it gets.
pub fn jump(sound: &[[f32; 2]]) -> f64 {
    let m = moments(sound);
    (4..m.len()).map(|i| loudness(m[i]) - loudness(m[i - 4]).max(-50.0)).fold(0.0, f64::max)
}

#[test]
fn it_reads_what_the_standard_says() {
    // A 997 Hz sine at full scale on one side is -3.01.
    let sine: Frames = (0..RATE * 2).map(|i| [(f64::from(i) * 997.0 * std::f64::consts::TAU / f64::from(RATE)).sin() as f32, 0.0]).collect();
    assert!((overall(&sine) + 3.01).abs() < 0.1, "{}", overall(&sine));
    assert!((loudest(&sine) + 3.01).abs() < 0.1 && peak(&sine).abs() < 0.01);
}

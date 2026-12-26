//! The material of each camo: two numbers for every point (how lit it is, and
//! a second quality), worked out from noise that comes round again, and the
//! colours they are read as. One field per camo is shared by its card back,
//! face band, chip rim and chip side, so a wave crosses all of them at once.

use std::{f32::consts::TAU, sync::OnceLock};

use super::{canvas::Rgba, Camo, ROUND};

/// The field's size: a card of 84 by 118 at one and a half points a unit.
pub(super) const WIDE: usize = 126;
pub(super) const TALL: usize = 177;
const FINE: f32 = 1.5;

/// The drawing's own dice (`mulberry32`), so that things lie where they lie in it.
pub(super) struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed)
    }

    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((f64::from(t ^ (t >> 14))) / 4_294_967_296.0) as f32
    }
}

struct Noise {
    places: [usize; 512],
    values: [f32; 1024],
}

fn noise() -> &'static Noise {
    static NOISE: OnceLock<Noise> = OnceLock::new();
    NOISE.get_or_init(|| {
        let mut dice = Dice::new(4242);
        Noise { places: std::array::from_fn(|_| (dice.next() * 512.0) as usize), values: std::array::from_fn(|_| dice.next()) }
    })
}

/// Value noise that repeats every `px` by `py`.
fn vn(x: f32, y: f32, px: i32, py: i32) -> f32 {
    let n = noise();
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let ix = (x.floor() as i32).rem_euclid(px) as usize;
    let iy = (y.floor() as i32).rem_euclid(py) as usize;
    let (ix1, iy1) = ((ix + 1) % px as usize, (iy + 1) % py as usize);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let at = |x: usize, y: usize| n.values[n.places[x] + y];
    let (a, b, d, e) = (at(ix, iy), at(ix1, iy), at(ix, iy1), at(ix1, iy1));
    let top = a + (b - a) * sx;
    top + (d + (e - d) * sx - top) * sy
}

fn fbm(x: f32, y: f32, px: i32, py: i32) -> f32 {
    vn(x, y, px, py) * 0.5 + vn(x * 2.0 + 17.3, y * 2.0 + 9.1, px * 2, py * 2) * 0.3 + vn(x * 4.0 + 5.7, y * 4.0 + 31.9, px * 4, py * 4) * 0.2
}

fn clamp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub(super) fn smooth_step(a: f32, b: f32, x: f32) -> f32 {
    let x = clamp((x - a) / (b - a));
    x * x * (3.0 - 2.0 * x)
}

/// Fills `a` and `b` for `camo` at `t` seconds into the round.
pub(super) fn fill(camo: Camo, t: f32, a: &mut [f32], b: &mut [f32]) {
    let turn = TAU * t / ROUND;
    let beat = t % 5.0;
    let part = t / ROUND;
    macro_rules! each {
        ($f:expr) => {{
            let f = $f;
            for y in 0..TALL {
                let v = (y as f32 + 0.5) / FINE;
                for x in 0..WIDE {
                    let u = (x as f32 + 0.5) / FINE;
                    let (la, lb): (f32, f32) = f(u, v);
                    a[y * WIDE + x] = la;
                    b[y * WIDE + x] = lb;
                }
            }
        }};
    }
    match camo {
        // Glacier ice: light in the ice and its cracks; frost creeping in.
        Camo::Yeti => {
            let (sweep, breath) = (-70.0 + beat / 2.0 * 270.0, 0.5 + 0.5 * (TAU * t / 5.0).sin());
            each!(|u: f32, v: f32| {
                let n = fbm(u * 0.06, v * 0.06, 6, 8);
                let r = (vn(u * 0.1 + 3.3, v * 0.1 + 1.7, 9, 12) * 2.0 - 1.0).abs();
                let r2 = (vn(u * 0.2 + 7.0, v * 0.2, 17, 24) * 2.0 - 1.0).abs();
                let crack = 0.12 * (1.0 - r * 20.0).max(0.0) + 0.1 * (1.0 - r2 * 22.0).max(0.0);
                let d = u + v * 0.5 - sweep;
                let band = (-d * d / 800.0).exp();
                let light = 0.13 + 0.36 * n + (1.0 - v / 118.0) * 0.12 + crack * (0.2 + 0.8 * band) + band * 0.2;
                let edge = u.min(84.0 - u).min(v).min(118.0 - v);
                (light, clamp((fbm(u * 0.17 + 40.0, v * 0.17, 15, 21) * 1.5 - 0.28 - edge / (8.5 + 3.0 * breath)) * 2.4))
            })
        }
        // Wing dust: sheen, and where on the colour shift.
        Camo::Mothman => {
            let (cx, cy, sweep) = (turn.cos() * 0.6, turn.sin() * 0.6, -50.0 + beat / 2.4 * 280.0);
            each!(|u: f32, v: f32| {
                let n = fbm(u * 0.045 + cx, v * 0.045 + cy, 4, 6);
                let d = u * 0.6 + v - sweep;
                (0.2 + 0.55 * n + 0.3 * (-d * d / 700.0).exp(), (u * 0.012 - v * 0.008 + n * 0.5 + part * 2.0).rem_euclid(1.0))
            })
        }
        // Hammered bronze: the marks lit from one side, and furnace heat.
        Camo::Minotaur => {
            let pulse = 0.5 + 0.5 * (TAU * t / 5.0 - 1.2).sin();
            each!(|u: f32, v: f32| {
                let n = fbm(u * 0.3, v * 0.3, 26, 36);
                let n2 = fbm(u * 0.3 + 0.42, v * 0.3 + 0.42, 26, 36);
                let (dx, dy) = (u - 42.0, v - 60.0);
                let heat = (-(118.0 - v) / 30.0).exp() * (0.3 + 0.6 * pulse) + 0.55 * (-(dx * dx + dy * dy) / 420.0).exp() * (0.4 + 0.6 * pulse);
                (0.3 + (n - n2) * 1.5 + 0.12 * vn(u * 0.04, v * 0.04, 4, 5), clamp(heat))
            })
        }
        // Deep green behind the feathers, the gust as a ring of light.
        Camo::Griffin => each!(|u: f32, v: f32| {
            let n = fbm(u * 0.05, v * 0.05, 5, 6);
            let (dx, dy) = (u - 40.0, v - 42.0);
            let far = (dx * dx + dy * dy).sqrt();
            (0.14 + 0.3 * n + 0.45 * (-(far - beat * 52.0).powi(2) / 240.0).exp() + 0.3 * (-far * far / 800.0).exp(), 0.0)
        }),
        // Lava flowing down under a black crust: heat, and the rock's grain.
        Camo::Cerberus => {
            let (flow, cx, cy, breath) = (part * 8.0, (turn * 2.0).cos() * 0.4, (turn * 2.0).sin() * 0.4, 0.82 + 0.18 * (TAU * t / 5.0 - 1.4).sin());
            each!(|u: f32, v: f32| {
                let w = fbm(u * 0.045 + cx, v * 0.045 + cy + 9.0, 4, 6);
                let n = fbm(u * 0.07 + w * 1.7, v * 0.07 - flow + w * 1.2, 6, 8);
                let ridge = 1.0 - (n * 2.0 - 1.0).abs();
                let heat = (ridge.powi(7) * 1.2 + smooth_step(0.55, 0.78, n) * 0.75) * breath + 0.03 + 0.16 * smooth_step(70.0, 118.0, v);
                (clamp(heat), vn(u * 0.42 + w * 6.0, (v * 0.07 - flow) * 6.0, 37, 48))
            })
        }
        // The deep: light webs through water, and ink.
        Camo::Kraken => {
            let (cx, cy, flow) = ((turn * 2.0).cos() * 0.5, (turn * 2.0).sin() * 0.5, part * 4.0);
            each!(|u: f32, v: f32| {
                let q = fbm(u * 0.045 + cx, v * 0.045 + cy, 5, 7);
                let q2 = fbm(u * 0.05 - cy + 11.0, v * 0.05 + cx + 4.0, 5, 7);
                let web = (1.0 - (q * 17.0).sin().abs()).powi(5) + 0.7 * (1.0 - (q2 * 15.0 + 1.0).sin().abs()).powi(5);
                (0.06 + web * (0.14 + 0.5 * (1.0 - v / 118.0).powi(2)), smooth_step(0.48, 0.8, fbm(u * 0.035 + 3.0, v * 0.035 + flow, 4, 4)))
            })
        }
        // Open sea: sun shafts from above and light webs.
        Camo::Megalodon => {
            let (cx, cy) = ((turn * 2.0).cos() * 0.5, (turn * 2.0).sin() * 0.5);
            each!(|u: f32, v: f32| {
                let deep = 1.0 - v / 118.0;
                let slant = (u - 42.0) / (v + 70.0);
                let ray = vn(slant * 34.0 + cx * 1.4 + 20.0, 3.3 + cy * 1.6, 64, 8);
                let q = fbm(u * 0.05 + cx, v * 0.05 + cy, 5, 7);
                let web = (1.0 - (q * 16.0).sin().abs()).powi(5);
                (0.05 + deep * 0.2 + ray * ray * 0.75 * deep.max(0.0).powf(0.7) + web * 0.3 * deep * deep, 0.0)
            })
        }
        // Ice that shifts colour: sheen, and where on the shift.
        Camo::FrostDragon => {
            let (cx, cy, sweep) = (turn.cos() * 0.6, turn.sin() * 0.6, beat / 2.2 * 250.0 - 40.0);
            each!(|u: f32, v: f32| {
                let n = fbm(u * 0.07 + cx, v * 0.07 + cy, 6, 9);
                let d = u + v - sweep;
                (0.22 + 0.5 * n + 0.38 * (-d * d / 600.0).exp(), (u * 0.008 + v * 0.006 + n * 0.55 + part * 2.0).rem_euclid(1.0))
            })
        }
        // Northern lights in three curtains: light, and height for the colour.
        Camo::Fenrir => each!(|u: f32, v: f32| {
            let mut light = 0.0;
            for k in 0..3 {
                let k = k as f32;
                let mid = 30.0 + k * 22.0 + 10.0 * (u * 0.055 + k * 2.1 + turn * (k + 1.0)).sin() + 5.0 * (u * 0.13 - turn * 2.0 + k).sin();
                let d = v - mid;
                let band = if d < 0.0 { (d / (20.0 + k * 5.0)).exp() } else { (-d * d / 12.0).exp() };
                let ray = 0.4 + 0.6 * vn(u * 0.8 + k * 13.0 + (turn + k).sin() * 2.0, k * 5.0 + 0.5 + turn.cos() * 1.3, 67, 16);
                light += band * ray * 0.55;
            }
            (light, clamp(v / 104.0 + 0.14 * (u * 0.05 + turn).sin()))
        }),
        // The lights in every colour.
        Camo::Walrus => each!(|u: f32, v: f32| {
            let mut light = 0.0;
            for k in 0..3 {
                let k = k as f32;
                let mid = 26.0 + k * 24.0 + 9.0 * (u * 0.06 + k * 1.7 + turn * (k + 1.0)).sin() + 5.0 * (u * 0.14 - turn * 2.0 + k).sin();
                let d = v - mid;
                let band = if d < 0.0 { (d / (24.0 + k * 5.0)).exp() } else { (-d * d / 14.0).exp() };
                let ray = 0.4 + 0.6 * vn(u * 0.7 + k * 11.0 + (turn + k).sin() * 2.0, k * 4.0 + 0.5 + turn.cos() * 1.3, 59, 16);
                light += band * ray * 0.42;
            }
            (light, (u * 0.008 + v * 0.002 + turn / TAU + 0.1 * (v * 0.05 + turn * 2.0).sin()).rem_euclid(1.0))
        }),
    }
}

type Rgb = [f32; 3];

fn blend(a: Rgb, b: Rgb, f: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
}

fn ramp(stops: &[(f32, Rgb)], f: f32) -> Rgb {
    if f <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        if f <= pair[1].0 {
            return blend(pair[0].1, pair[1].1, (f - pair[0].0) / (pair[1].0 - pair[0].0));
        }
    }
    stops[stops.len() - 1].1
}

fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let h = h.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    [h + 1.0 / 3.0, h, h - 1.0 / 3.0].map(|t| {
        let t = t.rem_euclid(1.0);
        255.0 * if t < 1.0 / 6.0 { p + (q - p) * 6.0 * t } else if t < 0.5 { q } else if t < 2.0 / 3.0 { p + (q - p) * (2.0 / 3.0 - t) * 6.0 } else { p }
    })
}

const ICE: [(f32, Rgb); 5] = [(0.0, [5.0, 26.0, 54.0]), (0.35, [14.0, 72.0, 122.0]), (0.6, [52.0, 150.0, 210.0]), (0.85, [190.0, 234.0, 255.0]), (1.0, [255.0; 3])];
const BRONZE: [(f32, Rgb); 5] = [(0.0, [12.0, 6.0, 3.0]), (0.3, [50.0, 25.0, 11.0]), (0.55, [116.0, 64.0, 30.0]), (0.8, [212.0, 148.0, 88.0]), (1.0, [255.0, 226.0, 180.0])];
const EMERALD: [(f32, Rgb); 4] = [(0.0, [2.0, 12.0, 9.0]), (0.4, [6.0, 58.0, 40.0]), (0.7, [24.0, 130.0, 86.0]), (1.0, [190.0, 240.0, 170.0])];
const LAVA: [(f32, Rgb); 6] = [(0.0, [9.0, 5.0, 5.0]), (0.16, [40.0, 9.0, 5.0]), (0.38, [158.0, 26.0, 6.0]), (0.6, [255.0, 104.0, 20.0]), (0.82, [255.0, 206.0, 104.0]), (1.0, [255.0, 250.0, 226.0])];
const ABYSS: [(f32, Rgb); 5] = [(0.0, [5.0, 3.0, 16.0]), (0.25, [26.0, 10.0, 60.0]), (0.55, [108.0, 44.0, 160.0]), (0.8, [255.0, 140.0, 210.0]), (1.0, [255.0, 236.0, 250.0])];
const OCEAN: [(f32, Rgb); 5] = [(0.0, [2.0, 9.0, 30.0]), (0.3, [8.0, 48.0, 110.0]), (0.6, [36.0, 128.0, 214.0]), (0.85, [160.0, 222.0, 255.0]), (1.0, [240.0, 252.0, 255.0])];
const LIGHTS: [(f32, Rgb); 3] = [(0.0, [150.0, 112.0, 255.0]), (0.45, [56.0, 206.0, 214.0]), (1.0, [70.0, 246.0, 168.0])];

/// The colour of the card's material.
fn card_colour(camo: Camo, a: f32, b: f32) -> Rgb {
    match camo {
        Camo::Yeti => blend(ramp(&ICE, a), [226.0, 243.0, 255.0].map(|x| x * (0.7 + 0.3 * clamp(a))), b * 0.93),
        Camo::Mothman => hsl(250.0 + 80.0 * (TAU * b).sin(), 0.8, 0.07 + 0.4 * a),
        Camo::Minotaur => {
            let c = ramp(&BRONZE, a);
            [c[0] + 255.0 * b * 0.5, c[1] + 92.0 * b * 0.5, c[2] + 18.0 * b * 0.5]
        }
        Camo::Griffin => ramp(&EMERALD, a),
        Camo::Cerberus => ramp(&LAVA, a).map(|x| x * if a < 0.2 { 0.6 + 0.9 * b } else { 1.0 }),
        Camo::Kraken => ramp(&ABYSS, a).map(|x| x * (1.0 - 0.78 * b)),
        Camo::Megalodon => ramp(&OCEAN, a),
        Camo::FrostDragon => hsl(216.0 + 52.0 * (TAU * b).sin(), 0.74, 0.06 + 0.42 * a),
        Camo::Fenrir => {
            let h = ramp(&LIGHTS, b);
            [3.0 + h[0] * a, 9.0 + h[1] * a, 9.0 + h[2] * a]
        }
        Camo::Walrus => {
            let h = hsl(b * 360.0, 0.85, 0.52);
            [5.0 + h[0] * a, 4.0 + h[1] * a, 8.0 + h[2] * a]
        }
    }
}

/// The same material in a chip value's own colour `v`.
fn chip_colour(camo: Camo, a: f32, b: f32, v: Rgb) -> Rgb {
    let value = |a: f32, low: f32, high: f32| {
        let (a, low) = (clamp(a), low.max(0.3));
        if a < 0.72 {
            v.map(|x| x * (low + (1.0 - low) * a / 0.72))
        } else {
            blend(v, [255.0; 3], (a - 0.72) / 0.28 * high * 0.7)
        }
    };
    let shift = |c: Rgb, red: f32, green: f32, blue: f32| [c[0] * (1.0 + red), c[1] * (1.0 + green), c[2] * (1.0 + blue)];
    match camo {
        Camo::Yeti => blend(value(a * 0.95 + 0.12, 0.34, 0.85), blend(v, [255.0; 3], 0.8), b * 0.9),
        Camo::Mothman => {
            let s = (TAU * b).sin();
            shift(value(a * 1.25 + 0.08, 0.16, 0.5), -s * 0.1, 0.0, s * 0.12)
        }
        Camo::Minotaur => {
            let c = value(a * 1.05, 0.2, 0.8);
            [c[0] + 255.0 * b * 0.3, c[1] + 110.0 * b * 0.3, c[2] + 30.0 * b * 0.3]
        }
        Camo::Griffin => value(a * 1.1 + 0.1, 0.2, 0.5),
        Camo::Cerberus => value(a * 1.05 + 0.06, 0.2, 0.9).map(|x| x * if a < 0.2 { 0.75 + 0.5 * b } else { 1.0 }),
        Camo::Kraken => value(a * 1.5 + 0.14, 0.2, 0.8).map(|x| x * (1.0 - 0.5 * b)),
        Camo::Megalodon => value(a * 1.05 + 0.16, 0.24, 0.8),
        Camo::FrostDragon => {
            let s = (TAU * b).sin();
            shift(value(a * 1.15 + 0.1, 0.24, 0.7), -s * 0.18, s * 0.05, s * 0.2)
        }
        Camo::Fenrir => value(a * 1.3 + 0.1, 0.16, 0.6),
        Camo::Walrus => {
            let k = clamp(a * 1.5) * 0.8;
            [8.0 + v[0] * k, 7.0 + v[1] * k, 10.0 + v[2] * k]
        }
    }
}

/// The black chip's: nearly black, a breath of the camo's light in it.
fn black_colour(camo: Camo, a: f32) -> Rgb {
    let g = 13.0 + clamp(a) * 20.0;
    let c = camo.light();
    blend([g, g, g + 2.0], [c.0, c.1, c.2], 0.1 * clamp(a))
}

/// Which colours the field is read in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Read {
    Card,
    /// A chip of this value (0 to 4).
    Chip(usize),
    Black,
}

const STEPS_A: usize = 64;
const STEPS_B: usize = 32;

/// Opaque premultiplied pixels by the two numbers.
pub(super) fn table(camo: Camo, read: Read) -> Vec<[u8; 4]> {
    let value = |v: usize| {
        let c: Rgba = super::canvas::hex(super::VALUES[v]);
        [c.0, c.1, c.2]
    };
    (0..STEPS_A * STEPS_B)
        .map(|i| {
            let (a, b) = ((i / STEPS_B) as f32 / (STEPS_A - 1) as f32, (i % STEPS_B) as f32 / (STEPS_B - 1) as f32);
            let c = match read {
                Read::Card => card_colour(camo, a, b),
                Read::Chip(v) => chip_colour(camo, a, b, value(v)),
                Read::Black => black_colour(camo, a),
            };
            let c = c.map(|x| x.clamp(0.0, 255.0) as u8);
            [c[0], c[1], c[2], 255]
        })
        .collect()
}

/// Reads the field through `table` into `out`, `WIDE` pixels a row, from row
/// `from` down.
pub(super) fn colour(a: &[f32], b: &[f32], table: &[[u8; 4]], from: usize, out: &mut [u8]) {
    for (i, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let at = from * WIDE + i;
        let x = (a[at].clamp(0.0, 1.0) * (STEPS_A as f32 - 0.001)) as usize;
        let y = (b[at].clamp(0.0, 1.0) * (STEPS_B as f32 - 0.001)) as usize;
        *pixel = table[x * STEPS_B + y];
    }
}

//! The three sceneries: the sky, the far country and what grows on the land of
//! each. All numbers are the approved drawings'.

use banada_core::village::Scenery;

use super::{
    blocks::{Camera, Glow, Paint, Rgb, Scene, Sky, Tile, Water, World, FOCUS},
    dice::{grain, Dice},
    land::{camera, Land, Plan, Snow, Wood},
    tone::{rgb, Tone},
    Place,
};
use crate::scene::alive::Daytime;

/// The far country's camera: how high it is, and how far its horizon is above
/// the land's far edge.
const EYE: f64 = 260.0;
const OVER: f64 = 34.0;
const FAR_CUBE: f64 = 160.0;

/// A paint of this line and base; the rest as most have it.
fn paint(family: u8, line: u32, base: u32) -> Paint {
    Paint { line: rgb(line), base: rgb(base), top: rgb(base), front: 0.62, side: 0.4, turn: 1.0, same: 0.18, other: 0.5, family, glow: 0.0 }
}

impl Paint {
    fn top(self, top: u32) -> Paint {
        Paint { top: rgb(top), ..self }
    }

    fn same(self, same: f32) -> Paint {
        Paint { same, ..self }
    }

    fn front(self, front: f32) -> Paint {
        Paint { front, ..self }
    }

    fn other(self, other: f32) -> Paint {
        Paint { other, ..self }
    }
}

/// The land's colours, as they were drawn.
struct Colors {
    snow: (u32, [u32; 3]),
    bank: (u32, u32, f32, f32),
    under: (u32, u32),
    path: (u32, [u32; 2], f32, f32),
    pond: (u32, [u32; 2]),
    /// Dark, less dark, a glint; the first two share a line.
    water: (u32, [u32; 2], u32, u32),
}

impl Colors {
    fn snow(&self, tone: Tone) -> Snow {
        let water = |line, base| paint(5, line, base).same(0.14);
        Snow {
            open: self.snow.1.map(|c| paint(1, self.snow.0, c).same(0.12).front(0.7)),
            bank: paint(2, self.bank.0, self.bank.1).same(self.bank.2).front(self.bank.3),
            under: paint(3, self.under.0, self.under.1).same(0.1),
            path: self.path.1.map(|c| paint(4, self.path.0, c).same(self.path.2).other(self.path.3)),
            pond: self.pond.1.map(|c| paint(5, self.pond.0, c).same(0.2)),
            water: [water(self.water.0, self.water.1[0]), water(self.water.0, self.water.1[1]), water(self.water.2, self.water.3)],
        }
        .toned(tone)
    }
}

fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

fn stops(tone: Tone, colors: &[(f32, u32)]) -> Vec<(f32, Rgb)> {
    colors.iter().map(|&(at, c)| (at, tone.themed(rgb(c)))).collect()
}

/// Square stars, by night, and a few in the twilight.
fn stars(tiles: &mut Vec<Tile>, place: &Place, tone: Tone, colors: &[u32], count: usize, low: f64) {
    const SIZES: [f64; 5] = [3.0, 3.0, 4.0, 5.0, 7.0];
    let strength = match tone.hour {
        Daytime::Night => 1.0,
        Daytime::Dawn | Daytime::Dusk => 0.4,
        Daytime::Day => return,
    };
    let mut dice = Dice::new(7);
    // As thick as they were drawn, however wide the picture is.
    for _ in 0..(count as f64 * (place.wide / 3262.0).max(1.0)) as usize {
        let at = [place.left + dice.next() * place.wide, dice.next().powf(1.3) * low].map(round);
        let size = SIZES[dice.below(5)];
        let color = tone.themed(rgb(colors[dice.below(colors.len())]));
        tiles.push(Tile { at, size: [size; 2], color, opacity: (0.25 + dice.next() * 0.6) as f32 * strength });
    }
}

/// A sun of blocks, `half` of them from its middle to its edge: what of it is
/// above `foot`. `colors`: at its middle's height, and at its top.
fn sun(tiles: &mut Vec<Tile>, at: [f64; 2], half: i32, foot: f64, colors: [Rgb; 2]) {
    const BLOCK: f64 = 24.0;
    for j in -half..half {
        for i in -half..half {
            let top = at[1] - f64::from(j + 1) * BLOCK;
            if (f64::from(i) + 0.5).hypot(f64::from(j) + 0.5) > f64::from(half) || top + BLOCK > foot + 0.5 {
                continue;
            }
            let color = super::blocks::mix(colors[0], colors[1], (j as f32 / half as f32).max(0.0));
            tiles.push(Tile { at: [at[0] + f64::from(i) * BLOCK, top], size: [BLOCK - 1.5; 2], color, opacity: 1.0 });
        }
    }
}

/// The sun of a day that has none in its drawing.
fn high_sun(sky: &mut Sky, tone: Tone, at: [f64; 2], half: i32) {
    if tone.hour != Daytime::Day {
        return;
    }
    let [low, high] = [0xffe89c, 0xfff6cc].map(|c| tone.themed(rgb(c)));
    sky.glows.push(Glow { at, radius: 300.0, color: high, opacity: 0.5 });
    sun(&mut sky.tiles, at, half, f64::MAX, [low, high]);
}

/// A row of mountains.
struct Range {
    seed: u32,
    away: f64,
    deep: i32,
    rough: f64,
    /// Snow lies from this many cubes up.
    snow: f64,
    /// From the picture's middle, how many cubes high, how wide.
    peaks: &'static [(f64, f64, f64)],
    cap: Paint,
    rock: Paint,
}

impl Range {
    fn raise(&self, world: &mut World, place: &Place) {
        // Only the top cubes of a column can be seen.
        const KEPT: i32 = 9;
        let (rough, snowline) = (grain(self.seed), grain(self.seed + 9));
        let first = round(self.away / world.size) as i32;
        let unit = world.size * FOCUS / self.away;
        let from = ((place.left - place.middle - 200.0) / unit * 1.25).floor() as i32;
        let to = ((place.left + place.wide - place.middle + 200.0) / unit * 1.25).ceil() as i32;
        let deep = f64::from(self.deep);
        for x in from..=to {
            for d in 0..self.deep {
                let (at, d) = (f64::from(x) * unit, f64::from(d));
                let high = self.peaks.iter().fold(0.0f64, |high, &(peak, up, wide)| {
                    let across = (at - peak).abs() / wide;
                    let along = (d - deep * 0.55).abs() / (deep * 0.62);
                    let down = across.max(along * 0.9) * 0.65 + (across + along) * 0.35;
                    high.max(up * (1.0 - down.powf(0.92)))
                });
                let high = (high + (rough.at(f64::from(x) * 0.45, d * 0.45) - 0.5) * self.rough).floor() as i32;
                let line = self.snow + (snowline.at(f64::from(x) * 0.5, d * 0.5) - 0.5) * 5.0;
                for y in (high - KEPT).max(0)..high {
                    world.put(x, y, first + d as i32, if f64::from(y) > line { self.cap } else { self.rock });
                }
            }
        }
    }
}

pub fn scene(scenery: Scenery, place: &Place, plan: &Plan, tone: Tone) -> Scene {
    match scenery {
        Scenery::Sunset => sunset(place, plan, tone),
        Scenery::Mountains => mountains(place, plan, tone),
        Scenery::Waterfall => waterfall(place, plan, tone),
    }
}

fn far_camera(place: &Place, haze: Rgb, from: f64, to: f64) -> Camera {
    Camera { x: place.middle, horizon: place.rim - OVER, eye: EYE, haze, haze_from: from, haze_to: to, thick: 0.8 }
}

/// Where the land's woods are: behind the friends' igloos, clear of the
/// middle and of the big tree. `left`: how far the wood on the left goes.
fn far_woods(place: &Place, x: f64, y: f64, left: f64, from: f64) -> bool {
    let (village, shore) = (place.village, place.shore[0]);
    y < place.rim + 44.0 && (x < left || (x > 1640.0 + village && x < 1970.0 + village && (x - 1790.0 - village).abs() > 80.0) || (x > from + shore && x < 2400.0 + shore))
}

fn near_woods(place: &Place, x: f64, y: f64, right: f64) -> bool {
    y > place.rim + 60.0 && y < place.rim + 170.0 && x < right && x > -420.0
}

fn mountains(place: &Place, plan: &Plan, tone: Tone) -> Scene {
    const LAND: Colors = Colors {
        snow: (0x3e63c2, [0x20387f, 0x1c3276, 0x192d6c]),
        bank: (0x86c8ff, 0x25418e, 0.13, 0.55),
        under: (0x6fb6ff, 0x13245c),
        path: (0x7fc0f4, [0x3a62b4, 0x456fc2], 0.22, 0.6),
        pond: (0x8fe9ff, [0x2a63b0, 0x3676c4]),
        water: (0x3f7fe0, [0x0f2664, 0x15327c], 0x7eeeff, 0x2c62b8),
    };
    let mut sky = Sky {
        stops: stops(tone, match tone.hour {
            Daytime::Night => &[(0.0, 0x050a1f), (0.55, 0x0d1a50), (1.0, 0x2a4aa4)],
            Daytime::Dawn => &[(0.0, 0x2c3474), (0.55, 0x7d74b8), (1.0, 0xffc4ac)],
            Daytime::Day => &[(0.0, 0x4f9be4), (0.55, 0x8cc6f6), (1.0, 0xd4eefe)],
            Daytime::Dusk => &[(0.0, 0x17164a), (0.55, 0x5a3f8c), (1.0, 0xf08a6c)],
        }),
        foot: place.rim,
        glows: Vec::new(),
        tiles: Vec::new(),
    };
    stars(&mut sky.tiles, place, tone, &[0xcfeaff, 0xcfeaff, 0xb79bff], 240, 430.0);
    high_sun(&mut sky, tone, [place.across * 0.28, 205.0], 4);
    let haze = tone.side(rgb(0x16286a));
    let mut far = World::new(FAR_CUBE);
    Range {
        seed: 3,
        away: 46000.0,
        deep: 12,
        rough: 4.0,
        snow: 11.0,
        peaks: &[(-1500.0, 26.0, 420.0), (-1150.0, 34.0, 460.0), (-620.0, 31.0, 430.0), (-150.0, 24.0, 380.0), (420.0, 32.0, 460.0), (900.0, 25.0, 400.0), (1500.0, 16.0, 500.0)],
        cap: tone.paint(paint(10, 0xa9cdf8, 0x3b5cb4).top(0x5f86d6).same(0.12)),
        rock: tone.grown(paint(11, 0x5264c8, 0x172561).same(0.14)),
    }
    .raise(&mut far, place);
    Range {
        seed: 5,
        away: 27000.0,
        deep: 12,
        rough: 3.0,
        snow: 8.0,
        peaks: &[(-1330.0, 19.0, 340.0), (-820.0, 24.0, 400.0), (-330.0, 13.0, 260.0), (40.0, 17.0, 300.0), (620.0, 20.0, 330.0), (1000.0, 8.0, 300.0)],
        cap: tone.paint(paint(10, 0xe8f6ff, 0x7ca2ee).top(0xb8d6ff).same(0.16)),
        rock: tone.grown(paint(11, 0x8a92ff, 0x22307e).top(0x3248a4).same(0.2)),
    }
    .raise(&mut far, place);
    let mut land = Land::new(place, plan, &LAND.snow(tone));
    let wood = Wood {
        leaf: tone.grown(Paint { turn: 0.75, ..paint(20, 0x3fd6a4, 0x0f3f55).top(0x1c6a72).same(0.12) }),
        snow: tone.paint(paint(21, 0xcdeaff, 0x4a78b8).top(0x9cc4ee).same(0.1)),
        trunk: tone.grown(paint(22, 0xe0925a, 0x4a2c30)),
    };
    land.trees(&wood, 60, 1, (7, 6), |x, y| far_woods(place, x, y, 930.0 + place.village, 2180.0));
    land.trees(&wood, 16, 4, (10, 5), |x, y| near_woods(place, x, y, 150.0));
    land.floes(place.shore, tone.paint(paint(23, 0xa6e4ff, 0x3a68b8).top(0x6f9fe4).same(0.12)));
    Scene {
        sky,
        water: None,
        far,
        far_camera: far_camera(place, haze, 20000.0, 85000.0),
        near: land.world,
        near_camera: camera(place, haze, 5600.0, 12000.0),
        bloom: bloom(tone, 0.35),
    }
}

/// By day the lights spill over less.
fn bloom(tone: Tone, night: f32) -> f32 {
    if tone.hour == Daytime::Day { night * 0.2 } else { night }
}

fn sunset(place: &Place, plan: &Plan, tone: Tone) -> Scene {
    const LAND: Colors = Colors {
        snow: (0x8a6fd0, [0x4a3d86, 0x42367c, 0x392f70]),
        bank: (0xffb0b8, 0x55458f, 0.12, 0.6),
        under: (0xff9f9a, 0x2c2358),
        path: (0xffc0a8, [0x8a5f9e, 0x986aa6], 0.2, 0.55),
        pond: (0xffd0e0, [0x6a62b8, 0x7c70c6]),
        water: (0x8a5fc8, [0x2a1f60, 0x38286f], 0xffb36b, 0xa4567c),
    };
    // This far north the sun stays by the horizon: night and evening are the
    // approved picture, and only the day lifts it a little.
    let tone = if tone.hour == Daytime::Dusk { tone.at(Daytime::Night) } else { tone };
    let day = tone.hour == Daytime::Day;
    let horizon = place.rim - OVER;
    let mut sky = Sky {
        stops: stops(tone, match tone.hour {
            Daytime::Dawn => &[(0.0, 0x3a3a7c), (0.35, 0x7a68ac), (0.65, 0xc890b8), (0.86, 0xffb8a4), (1.0, 0xffdc9c)],
            Daytime::Day => &[(0.0, 0x5c9ce0), (0.35, 0x90b8ec), (0.65, 0xc8cdf0), (0.86, 0xffdcc8), (1.0, 0xffeab8)],
            _ => &[(0.0, 0x0c0a2a), (0.35, 0x2a1a5e), (0.65, 0x74347f), (0.86, 0xd9626f), (1.0, 0xffab6a)],
        }),
        foot: place.rim - 20.0,
        glows: Vec::new(),
        tiles: Vec::new(),
    };
    stars(&mut sky.tiles, place, tone, &[0xffe9d8, 0xd8c8ff], 150, 300.0);
    let middle = [place.middle - 560.0, horizon - if day { 120.0 } else { 0.0 }];
    sky.glows.push(Glow { at: middle, radius: 620.0, color: tone.themed(rgb(0xffbe6e)), opacity: 0.55 });
    let colors = match tone.hour {
        Daytime::Dawn => [0xffb878, 0xfff0b8],
        Daytime::Day => [0xffd884, 0xfff6cc],
        _ => [0xff9660, 0xfff0a6],
    };
    sun(&mut sky.tiles, middle, 9, horizon, colors.map(|c| tone.themed(rgb(c))));
    clouds(&mut sky.tiles, place, tone);
    let mut far = World::new(FAR_CUBE);
    Range {
        seed: 8,
        away: 40000.0,
        deep: 9,
        rough: 3.0,
        snow: 7.0,
        peaks: &[(-1500.0, 20.0, 330.0), (-1130.0, 11.0, 240.0), (60.0, 9.0, 300.0), (420.0, 22.0, 360.0), (800.0, 14.0, 320.0), (1250.0, 7.0, 300.0)],
        cap: tone.paint(paint(10, 0xffc4b0, 0x9a5f9e).top(0xffb4a4).same(0.14)),
        rock: tone.grown(paint(11, 0xa878e8, 0x3a2770).top(0x6a4696).same(0.18)),
    }
    .raise(&mut far, place);
    let mut land = Land::new(place, plan, &LAND.snow(tone));
    let wood = Wood {
        leaf: tone.grown(Paint { turn: 0.7, ..paint(20, 0x7f7be8, 0x2a2766).top(0x4a4796).same(0.12) }),
        snow: tone.paint(paint(21, 0xffd0c8, 0x8f649e).top(0xffc0b4).same(0.1)),
        trunk: tone.grown(paint(22, 0xe0925a, 0x4a2c30)),
    };
    land.trees(&wood, 16, 1, (6, 5), |x, y| far_woods(place, x, y, 260.0, 2180.0));
    land.trees(&wood, 12, 4, (9, 5), |x, y| near_woods(place, x, y, 100.0));
    land.floes(place.shore, tone.paint(paint(23, 0xffc8c0, 0x8a5a9c).top(0xe8a0ac).same(0.12)));
    let haze = tone.side(rgb(0x7a3f86));
    Scene {
        sky,
        water: Some(open_sea(place, tone)),
        far,
        far_camera: far_camera(place, haze, 24000.0, 110_000.0),
        near: land.world,
        near_camera: camera(place, haze, 5000.0, 13500.0),
        bloom: bloom(tone, 0.3),
    }
}

/// Clouds of flat blocks over the sunset.
fn clouds(tiles: &mut Vec<Tile>, place: &Place, tone: Tone) {
    const BLOCK: [f64; 2] = [24.0, 14.4];
    let colors = match tone.hour {
        Daytime::Dawn => [0xffc8b4, 0xe8a0b8, 0xa888c8],
        Daytime::Day => [0xffffff, 0xfff0ec, 0xe4e4fc],
        _ => [0xff9a8a, 0xb0588c, 0x7a4490],
    };
    let mut dice = Dice::new(14);
    for _ in 0..9 {
        let x = place.left + 300.0 + dice.next() * (place.wide - 300.0);
        let y = 250.0 + dice.next() * 170.0;
        let long = 8 + dice.below(12) as i32;
        for (j, color) in (0..).zip(colors) {
            let mut i = j * 2 + dice.below(2) as i32;
            while i < long - j * 2 - dice.below(2) as i32 {
                let at = [x + f64::from(i) * BLOCK[0], y - f64::from(j) * BLOCK[1]];
                tiles.push(Tile { at, size: BLOCK.map(|v| v - 1.5), color: tone.themed(rgb(color)), opacity: 0.5 });
                i += 1;
            }
        }
    }
}

/// The sea out to the horizon, with the sun's strip on it.
fn open_sea(place: &Place, tone: Tone) -> Water {
    const ROWS: std::ops::Range<i32> = 130..620;
    let mut dice = Dice::new(6);
    let rows = ROWS
        .map(|z| {
            let unit = FOCUS / f64::from(z);
            let first = ((place.left - place.middle) / unit).floor() as i32;
            let last = ((place.left + place.wide - place.middle) / unit).ceil() as i32;
            let tiles = (first..=last).map(|x| {
                let off = (f64::from(x) * unit + 560.0).abs();
                let roll = dice.next();
                match (off < 200.0 * (0.5 + roll), roll) {
                    (true, r) if r > 0.45 => 2,
                    (true, _) => 1,
                    (false, r) => u8::from(r > 0.9),
                }
            });
            (first, tiles.collect())
        })
        .collect();
    Water {
        tile: FAR_CUBE,
        first: ROWS.start,
        rows,
        paints: [rgb(0x4a2c74), rgb(0xc86a78), rgb(0xffb880).map(|v| v * 1.2)].map(|c| tone.side(c)),
        lines: [0xa86fc8, 0xffb36b, 0xfff0c0].map(|c| tone.line(rgb(c))),
    }
}

fn waterfall(place: &Place, plan: &Plan, tone: Tone) -> Scene {
    const LAND: Colors = Colors {
        snow: (0x3f86b4, [0x1b4468, 0x183c60, 0x153455]),
        bank: (0x7ff0ff, 0x1f5076, 0.13, 0.5),
        under: (0x5fd0ee, 0x0e2c48),
        path: (0x8ff0ff, [0x2f7a9c, 0x3a8aac], 0.22, 0.6),
        pond: (0x9ff6ff, [0x2a84b0, 0x389cc4]),
        water: (0x38b0d8, [0x0b3150, 0x104064], 0x7eeeff, 0x2a86a8),
    };
    let mut sky = Sky {
        stops: stops(tone, match tone.hour {
            Daytime::Night => &[(0.0, 0x040a1c), (0.6, 0x0b2547), (1.0, 0x1c6a8c)],
            Daytime::Dawn => &[(0.0, 0x2a4078), (0.6, 0xa090c0), (1.0, 0xffd0b8)],
            Daytime::Day => &[(0.0, 0x4aa4e0), (0.6, 0x94d4f4), (1.0, 0xd4f4fc)],
            Daytime::Dusk => &[(0.0, 0x141a48), (0.6, 0x7a4a88), (1.0, 0xf4946c)],
        }),
        foot: place.rim,
        glows: Vec::new(),
        tiles: Vec::new(),
    };
    stars(&mut sky.tiles, place, tone, &[0xcfeaff, 0xaef4ff, 0xb79bff], 260, 480.0);
    high_sun(&mut sky, tone, [place.middle + 450.0, 165.0], 3);
    let mut far = World::new(FAR_CUBE);
    canyon(&mut far, place, tone);
    let mut land = Land::new(place, plan, &LAND.snow(tone));
    let crystals = [(30, 0xff8fc4, 0x7a2c66), (31, 0xb49cff, 0x46349a), (32, 0x5ef2c2, 0x1a6a66), (33, 0x7ff0ff, 0x1f6f94)]
        .map(|(family, line, base)| tone.grown(Paint { glow: 0.35, ..paint(family, line, base).top(line).same(0.2) }));
    land.crystals(&crystals, 34, 31, |x, y| {
        far_woods(place, x, y - 2.0, 930.0 + place.village, 2200.0) || (y < place.rim + 150.0 && x < 130.0 && x > -420.0)
    });
    land.floes(place.shore, tone.paint(paint(23, 0xb0f4ff, 0x2f7ea6).top(0x7accea).same(0.12)));
    let haze = tone.side(rgb(0x123a5e));
    Scene {
        sky,
        water: None,
        far,
        far_camera: far_camera(place, haze, 14000.0, 60000.0),
        near: land.world,
        near_camera: camera(place, haze, 5600.0, 12500.0),
        bloom: bloom(tone, 0.42),
    }
}

/// The canyon's walls, high at both sides, and the frozen fall between them.
fn canyon(world: &mut World, place: &Place, tone: Tone) {
    const AWAY: i32 = 100;
    let ice = tone.grown(paint(10, 0x59c8ee, 0x12406a).top(0x5fb4dc).same(0.16));
    let violet = tone.grown(paint(10, 0x7f8cff, 0x1c2f70).top(0x6f8ae0).same(0.16));
    let snow = tone.paint(paint(11, 0x9fe6f8, 0x2f7296).top(0x5aa6c4).same(0.12));
    let fall = |family, line, base| tone.paint(paint(family, line, base).same(0.45).other(0.6).front(0.8));
    let falls = [fall(12, 0x8ff0ff, 0x1f86b4), fall(13, 0xc8fbff, 0x48bfe4), fall(14, 0xe8feff, 0xa4ecfa)];
    let (rough, jag) = (grain(21), grain(4));
    let mut dice = Dice::new(3);
    // Map units to a cube.
    let unit = FOCUS / f64::from(AWAY);
    // Beside the greeting, and in a narrow window beyond it.
    let fall_at = place.middle - if place.wide / place.high > 1.7 { 690.0 } else { 390.0 };
    let from = ((place.left - place.middle - 100.0) / unit).floor() as i32;
    let to = ((place.left + place.wide - place.middle + 100.0) / unit).ceil() as i32;
    let lip = round((place.rim - 190.0) / unit) as i32;
    for x in from..=to {
        let (across, at) = (f64::from(x), place.middle + f64::from(x) * unit);
        let off = ((at - fall_at) / unit).abs();
        let (falling, near) = (off < 4.6, off < 7.0);
        let side = if at < place.middle { (place.middle + 80.0 - at) / 1150.0 } else { (at - place.middle - 520.0) / 760.0 };
        let high = 6.0 + side.clamp(0.0, 1.0) * ((place.rim - 300.0) / unit - 6.0) + (rough.at(across * 0.16, 1.0) - 0.5) * 7.0;
        let high = if near { lip } else { round(high / 2.0) as i32 * 2 };
        for d in 0..4 {
            let out = (jag.at(across * 0.33, 7.0) * 3.0) as i32 + if near && !falling { 2 } else { 0 };
            let more = if d > 0 { (rough.at(across * 0.5, f64::from(d * 3)) * 3.0) as i32 } else { 0 };
            let top = high + d * 2 + more;
            let z = AWAY + d - if falling { -2 } else { out };
            for y in (if d > 0 { (top - 6).max(0) } else { 0 })..top {
                let up = f64::from(y);
                let paint = if falling && d == 0 {
                    let light = jag.at(across * 0.9, up * 0.13) * 0.8 + dice.next() * 0.25;
                    falls[if light > 0.72 { 2 } else { usize::from(light > 0.4) }]
                } else if y >= top - 1 {
                    snow
                } else if rough.at(across * 0.12, up * 0.07) > 0.55 {
                    violet
                } else {
                    ice
                };
                world.put(x, y, z, paint);
            }
        }
        // Icicles off the ledges.
        if !falling && dice.next() > 0.7 {
            let long = 3 + dice.below(5) as i32;
            let first = high - 1 - dice.below(4) as i32;
            for y in 0..long {
                world.put(x, first - y, AWAY - 3, snow);
            }
        }
    }
    // The fall itself: strands of ice, each its own colour, depth and length,
    // over a lip and onto a heap.
    let middle = round((fall_at - place.middle) / unit) as i32;
    let mut dice = Dice::new(77);
    for i in -5i32..=5 {
        let edge = f64::from(i.abs()) / 5.5;
        let deep = 1 + round((1.0 - edge) * 2.0 + dice.next() * 1.6) as i32;
        let mut paint = [falls[0], falls[1], falls[2], falls[0]][dice.below(4)];
        let low = if i.abs() > 3 { 4 + dice.below(7) as i32 } else { 0 };
        let high = lip + 1 - if i.abs() > 4 { 2 } else { 0 };
        for y in low..=high {
            if dice.next() > 0.86 {
                paint = falls[dice.below(3)];
            }
            for d in 0..deep {
                world.put(middle + i, y, AWAY + 1 - d - i32::from(y < 4), paint);
            }
        }
        for d in -1..3 {
            world.put(middle + i, high + 1, AWAY + 1 - d, snow);
        }
    }
    for i in -9i32..=9 {
        let high = round(3.4 - f64::from(i.abs()) * 0.36 + dice.next() * 1.2) as i32;
        for y in 0..high {
            for d in 0..3 {
                world.put(middle + i, y, AWAY - 3 - d, if y == high - 1 { snow } else { falls[0] });
            }
        }
    }
}

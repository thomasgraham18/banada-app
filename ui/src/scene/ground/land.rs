//! The land everything stands on, as cubes: the plan of it (`super::plan`)
//! read tile by tile, a step up where friends and you live, a dug path, and
//! water where there is no land. Also what grows on it.

use eframe::egui::{pos2, Rect};

use super::{
    blocks::{Camera, Paint, World, FOCUS},
    dice::{grain, Dice},
    tone::Tone,
    Place,
};

/// How large the land's cubes are, and how high the camera is over it.
const CUBE: f64 = 40.0;
const EYE: f64 = 1300.0;
/// The ground's top is one cube under a bank's; the water's is two lower.
const WATER: i32 = -3;

/// What the plan says a tile is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Water,
    Snow,
    Bank,
    Path,
    Pond,
}

/// The plan, drawn: what is where, in map units.
pub struct Plan {
    pub rgba: Vec<u8>,
    pub size: [usize; 2],
    pub left: f64,
    /// Pixels to a map unit.
    pub unit: f64,
}

impl Plan {
    fn at(&self, x: f64, y: f64) -> Kind {
        let [w, h] = self.size;
        let i = (((x - self.left) * self.unit).floor().max(0.0) as usize).min(w - 1);
        let j = ((y * self.unit).floor().max(0.0) as usize).min(h - 1);
        let p = &self.rgba[(j * w + i) * 4..][..3];
        let [r, g, b] = [p[0], p[1], p[2]].map(u32::from);
        if r + g + b < 150 {
            Kind::Water
        } else if r > 120 && g > 120 && b > 120 {
            Kind::Pond
        } else if b >= r && b >= g {
            Kind::Path
        } else if g >= r {
            Kind::Bank
        } else {
            Kind::Snow
        }
    }
}

/// The land's paints.
pub struct Snow {
    /// Open snow, in three depths.
    pub open: [Paint; 3],
    pub bank: Paint,
    pub under: Paint,
    pub path: [Paint; 2],
    pub pond: [Paint; 2],
    pub water: [Paint; 3],
}

/// A tile of land: its cube, and where its middle is on the map.
#[derive(Clone, Copy)]
pub struct Tile {
    x: i32,
    z: i32,
    pub at: [f64; 2],
    pub kind: Kind,
}

pub struct Land {
    pub world: World,
    pub tiles: Vec<Tile>,
    x: f64,
    lift: f64,
    homes: Vec<Rect>,
}

pub fn camera(place: &Place, haze: [f32; 3], from: f64, to: f64) -> Camera {
    Camera { x: place.middle, horizon: place.lift - 50.0, eye: EYE, haze, haze_from: from, haze_to: to, thick: 1.0 }
}

impl Land {
    pub fn new(place: &Place, plan: &Plan, snow: &Snow) -> Land {
        let mut land = Land { world: World::new(CUBE), tiles: Vec::new(), x: place.middle, lift: place.lift, homes: place.homes.clone() };
        let (mut dice, depth) = (Dice::new(5), grain(12));
        let row = |y: f64| FOCUS * EYE / y / CUBE;
        let near = row(place.high - place.lift + 90.0).floor() as i32 - 1;
        let far = row(place.rim - place.lift + 20.0).ceil() as i32 + 4;
        for z in near..=far {
            let away = (f64::from(z) + 0.5) * CUBE;
            let scale = FOCUS / away;
            let tile = |x: f64| (x - place.middle) / scale / CUBE;
            let left = tile(place.left - 60.0).floor() as i32 - 3;
            let right = tile(place.left + place.wide + 60.0).ceil() as i32 + 3;
            for x in left..=right {
                let at = [place.middle + (f64::from(x) + 0.5) * CUBE * scale, place.lift - 50.0 + EYE * scale];
                let kind = plan.at(at[0], at[1]);
                let deep = depth.at(f64::from(x) * 0.13, f64::from(z) * 0.13);
                let roll = dice.next();
                if kind == Kind::Water {
                    // Behind the land's far edge is the far country, not water.
                    if at[1] < place.rim + 8.0 && at[0] < 2300.0 + place.shore[0] {
                        continue;
                    }
                    let glint = if roll > 0.985 { 2 } else { usize::from(roll > 0.86) };
                    land.world.put(x, WATER, z, snow.water[glint]);
                    continue;
                }
                let (top, paint) = match kind {
                    Kind::Bank => (0, snow.bank),
                    Kind::Path => (-1, snow.path[usize::from(roll > 0.8)]),
                    Kind::Pond => (-1, snow.pond[usize::from(roll > 0.85)]),
                    _ => (-1, snow.open[if deep > 0.62 { 0 } else if deep > 0.4 { 1 } else { 2 }]),
                };
                land.world.put(x, top, z, paint);
                for y in WATER..top {
                    land.world.put(x, y, z, snow.under);
                }
                land.tiles.push(Tile { x, z, at, kind });
            }
        }
        land
    }

    /// The open snow where `at` (map units) holds.
    fn open(&self, at: impl Fn(f64, f64) -> bool) -> Vec<Tile> {
        self.tiles.iter().filter(|t| t.kind == Kind::Snow && at(t.at[0], t.at[1])).copied().collect()
    }

    /// Whether something `high` cubes tall and `reach` to each side, growing
    /// here, would stand in front of a friend's place.
    fn blocks(&self, tile: Tile, high: f64, reach: f64) -> bool {
        let [x, y] = tile.at;
        let scale = (y - self.lift + 50.0) / EYE;
        let cube = CUBE * scale;
        // Its nearest cubes are lower in the picture than its foot.
        let near = y + (reach + 0.5) * cube * scale * EYE / FOCUS;
        let half = (reach + 1.0) * cube;
        let room = Rect::from_min_max(pos2((x - half) as f32, (y - (high + 1.0) * cube) as f32), pos2((x + half) as f32, near as f32));
        self.homes.iter().any(|home| room.bottom() > home.bottom() && room.intersects(*home))
    }

    /// `count` spruces somewhere `at` holds, `tall` cubes high and up to so
    /// many more.
    pub fn trees(&mut self, wood: &Wood, count: usize, seed: u32, tall: (i32, i32), at: impl Fn(f64, f64) -> bool) {
        let mut dice = Dice::new(seed);
        let tiles = self.open(at);
        if tiles.is_empty() {
            return;
        }
        for _ in 0..count {
            let tile = tiles[dice.below(tiles.len())];
            let high = tall.0 + dice.below(tall.1 as usize) as i32;
            let capped = dice.next() > 0.45;
            if !self.blocks(tile, f64::from(high), 3.0) {
                self.spruce(tile, high, wood, capped);
            }
        }
    }

    fn spruce(&mut self, Tile { x, z, .. }: Tile, high: i32, wood: &Wood, capped: bool) {
        self.world.put(x, 0, z, wood.trunk);
        for i in 0..high {
            let left = high - i;
            let mut reach = ((left + 1) / 3).min(3);
            if left % 3 == 1 {
                reach = (reach - 1).max(0);
            }
            let paint = if capped && left <= 2 { wood.snow } else { wood.leaf };
            for a in -reach..=reach {
                for b in -reach..=reach {
                    if !(reach > 1 && a.abs() == reach && b.abs() == reach) {
                        self.world.put(x + a, i + 1, z + b, paint);
                    }
                }
            }
        }
    }

    /// Clusters of crystals somewhere `at` holds.
    pub fn crystals(&mut self, paints: &[Paint; 4], count: usize, seed: u32, at: impl Fn(f64, f64) -> bool) {
        const STEMS: [(i32, i32, f64); 6] = [(0, 0, 1.0), (1, 0, 0.7), (0, 1, 0.6), (-1, 0, 0.45), (0, -1, 0.35), (1, -1, 0.25)];
        let mut dice = Dice::new(seed);
        let tiles = self.open(at);
        if tiles.is_empty() {
            return;
        }
        for _ in 0..count {
            let tile = tiles[dice.below(tiles.len())];
            let paint = paints[dice.below(4)];
            let high = 3.0 + dice.below(6) as f64;
            if self.blocks(tile, high, 1.0) {
                continue;
            }
            for (a, b, share) in STEMS {
                for y in 0..(high * share).ceil() as i32 {
                    self.world.put(tile.x + a, y, tile.z + b, paint);
                }
            }
        }
    }

    /// Blocks of ice out on the water, clear of where the lighthouse and the
    /// harbour go.
    pub fn floes(&mut self, shore: [f64; 2], paint: Paint) {
        // Where (the shore's units), how wide, how deep, how high.
        const AT: [(u32, f64, i32, i32, i32); 5] =
            [(3390, 800.0, 4, 3, 1), (2790, 640.0, 3, 2, 1), (2890, 560.0, 2, 2, 1), (3700, 905.0, 6, 4, 4), (3900, 680.0, 5, 4, 3)];
        for (x, y, wide, deep, high) in AT {
            let scale = (y + shore[1] - self.lift + 50.0) / EYE;
            let cube = |v: f64| (v / CUBE + 0.5).floor() as i32;
            let (left, near) = (cube((f64::from(x) + shore[0] - self.x) / scale), cube(FOCUS / scale));
            let mut dice = Dice::new(x);
            for a in 0..wide {
                for b in 0..deep {
                    if wide > 3 && (a == 0 || a == wide - 1) && (b == 0 || b == deep - 1) {
                        continue;
                    }
                    let up = if high == 1 {
                        1
                    } else {
                        let middle = 1.0 - (f64::from(a) - f64::from(wide) / 2.0).abs() / f64::from(wide);
                        ((f64::from(high) * middle * (0.7 + dice.next() * 0.6) + 0.5).floor() as i32).max(1)
                    };
                    for q in 0..up {
                        self.world.put(left + a, WATER + 1 + q, near + b, paint);
                    }
                }
            }
        }
    }
}

/// A spruce's paints.
pub struct Wood {
    pub leaf: Paint,
    pub snow: Paint,
    pub trunk: Paint,
}

impl Snow {
    pub fn toned(self, tone: Tone) -> Snow {
        // Darker than it was drawn, so what stands on it stands out.
        const DIM: f32 = 0.72;
        let dim = |p: Paint| tone.paint(Paint { base: p.base.map(|v| v * DIM), top: p.top.map(|v| v * DIM), ..p });
        Snow {
            open: self.open.map(dim),
            bank: dim(self.bank),
            under: dim(self.under),
            path: self.path.map(dim),
            pond: self.pond.map(dim),
            water: self.water.map(|p| tone.grown(p)),
        }
    }
}

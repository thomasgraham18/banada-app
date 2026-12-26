//! What stands on the island: who, where, and the trees, flag and fire, which
//! are made of the island's own blocks, only smaller.

use std::{collections::HashSet, sync::LazyLock};

use eframe::egui::{pos2, vec2, Pos2, Rect};

use super::{at, Kind};

/// Something that stands on the island: in which column, how large in the
/// drawing, how far its picture reaches under its column's middle, and how
/// much of the island has to stand for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub x: usize,
    pub y: usize,
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub from: f32,
}

impl Spot {
    pub const fn new(x: usize, y: usize, w: f32, h: f32) -> Spot {
        Spot { x, y, w, h, dy: 10.0, from: 0.0 }
    }

    pub const fn low(self, dy: f32) -> Spot {
        Spot { dy, ..self }
    }

    pub const fn from(self, share: f32) -> Spot {
        Spot { from: share, ..self }
    }

    /// Where its picture goes, `high` blocks up: standing on the bottom middle
    /// of this.
    pub fn place(&self, high: f32) -> Rect {
        let foot = at(self.x, self.y, high) + vec2(0.0, self.dy * 0.7);
        Rect::from_min_max(foot - vec2(self.w / 2.0, self.h), foot + vec2(self.w / 2.0, 0.0))
    }

    /// Where the pointer is on the thing itself, its ground being at `c`. Its
    /// feet and the tile round them belong to the block.
    pub fn body(&self, c: Pos2) -> Rect {
        Rect::from_min_max(pos2(c.x - self.w * 0.32, c.y - self.h * 0.92), pos2(c.x + self.w * 0.32, c.y - 9.0))
    }
}

/// Something on the island as the pointer meets it. `model`: made of blocks;
/// else whoever draws the island draws it.
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    pub who: String,
    pub spot: Spot,
    pub model: Option<Model>,
}

/// The things made of blocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model {
    GreatSpruce,
    Spruce,
    Flag,
    Fire,
    Snowman,
}

impl Model {
    /// The block a middle click takes from it.
    pub fn gives(self) -> Option<Kind> {
        match self {
            Model::GreatSpruce | Model::Spruce => Some(Kind::Wood),
            Model::Fire => Some(Kind::Lamp),
            Model::Flag | Model::Snowman => None,
        }
    }
}

/// What a little block of a model is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Bit {
    Leaf,
    Snowy,
    Star,
    Bark,
    Pole,
    Mint,
    Ember,
    Flame,
    White,
    Coal,
    Hat,
}

/// A little block, and which of its sides show.
#[derive(Clone, Copy, Debug)]
pub(super) struct Voxel {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub bit: Bit,
    pub top: bool,
    pub left: bool,
    pub right: bool,
}

/// Blocks `scale` as large as the island's, back to front.
pub(super) struct Voxels {
    pub scale: f32,
    pub cubes: Vec<Voxel>,
}

fn voxels(scale: f32, mut list: Vec<(i32, i32, i32, Bit)>) -> Voxels {
    let has: HashSet<(i32, i32, i32)> = list.iter().map(|b| (b.0, b.1, b.2)).collect();
    list.sort_by_key(|b| b.0 + b.1 + b.2);
    let cubes = list
        .into_iter()
        .map(|(x, y, z, bit)| Voxel { x, y, z, bit, top: !has.contains(&(x, y, z + 1)), left: !has.contains(&(x, y + 1, z)), right: !has.contains(&(x + 1, y, z)) })
        .filter(|c| c.top || c.left || c.right)
        .collect();
    Voxels { scale, cubes }
}

/// Each layer: how wide, and whether its corners are off; snow lies on every
/// step.
fn spruce(layers: &[(i32, bool)], star: bool) -> Voxels {
    let mut list = vec![(0, 0, 0, Bit::Bark), (0, 0, 1, Bit::Bark)];
    let mut leaves = HashSet::new();
    for (i, &(r, round)) in layers.iter().enumerate() {
        let z = i as i32 + 2;
        for x in -r..=r {
            for y in -r..=r {
                if !round || x.abs() + y.abs() < 2 * r {
                    list.push((x, y, z, Bit::Leaf));
                    leaves.insert((x, y, z));
                }
            }
        }
    }
    for b in &mut list {
        if b.3 == Bit::Leaf && !leaves.contains(&(b.0, b.1, b.2 + 1)) {
            b.3 = Bit::Snowy;
        }
    }
    if star {
        list.push((0, 0, layers.len() as i32 + 2, Bit::Star));
    }
    voxels(0.36, list)
}

static GREAT: LazyLock<Voxels> = LazyLock::new(|| {
    spruce(&[(2, false), (2, false), (2, true), (2, true), (1, false), (1, false), (1, true), (1, true), (0, false), (0, false)], true)
});
static SPRUCE: LazyLock<Voxels> = LazyLock::new(|| spruce(&[(2, true), (2, true), (1, false), (1, false), (1, true), (0, false), (0, false)], false));
static FLAG: LazyLock<Voxels> = LazyLock::new(|| {
    let mut list: Vec<_> = (0..13).map(|z| (0, 0, z, Bit::Pole)).collect();
    list.push((0, 0, 13, Bit::Star));
    for (x, from, n) in [(1, 7, 5), (2, 7, 5), (3, 7, 5), (4, 8, 3), (5, 9, 1)] {
        list.extend((0..n).map(|z| (x, 0, from + z, Bit::Mint)));
    }
    voxels(0.2, list)
});

/// Whoever plays without being known here: a snowman with a hat and a scarf.
static SNOWMAN: LazyLock<Voxels> = LazyLock::new(|| {
    let mut list = Vec::new();
    // Each layer: how wide, whether its corners are off, and of what.
    let body = [(2, true, Bit::White); 3].into_iter().chain([(1, false, Bit::Mint)]).chain([(1, false, Bit::White); 4]);
    for (z, (r, round, bit)) in body.chain([(2, true, Bit::Hat), (1, false, Bit::Hat), (1, false, Bit::Hat)]).enumerate() {
        for x in -r..=r {
            list.extend((-r..=r).filter(|y| !round || i32::abs(x) + y.abs() < 2 * r).map(|y| (x, y, z as i32, bit)));
        }
    }
    for b in &mut list {
        match (b.0, b.1, b.2) {
            (0, 1, 5) | (1, 0, 5) => b.3 = Bit::Coal,
            (1, 1, 4) => b.3 = Bit::Ember,
            _ => {}
        }
    }
    list.extend([(-2, 2, 2, Bit::Bark), (-3, 3, 3, Bit::Bark), (2, -2, 2, Bit::Bark), (3, -3, 3, Bit::Bark)]);
    voxels(0.2, list)
});

/// Two logs each way, and flames that never stand still: `t` in seconds, or
/// `None` while nothing moves.
fn fire(t: Option<f64>) -> Voxels {
    let mut list: Vec<_> = (-2..=2).flat_map(|i| [(i, -1, 0, Bit::Bark), (i, 1, 0, Bit::Bark)]).collect();
    for (i, (x, y)) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1)].into_iter().enumerate() {
        let tall = match i {
            0 => 5,
            1..=4 => 3,
            _ => 1,
        };
        let flicker = t.map_or(0, |t| (0.9 * (t * 1000.0 / 170.0 + i as f64 * 2.1).sin()).round() as i32);
        for z in 0..tall + flicker {
            list.push((x, y, z + 1, if i > 0 && (i > 4 || z < 1) { Bit::Ember } else { Bit::Flame }));
        }
    }
    voxels(0.26, list)
}

/// Run `f` on a model's blocks.
pub(super) fn built<R>(model: Model, t: Option<f64>, f: impl FnOnce(&Voxels) -> R) -> R {
    match model {
        Model::GreatSpruce => f(&GREAT),
        Model::Spruce => f(&SPRUCE),
        Model::Flag => f(&FLAG),
        Model::Fire => f(&fire(t)),
        Model::Snowman => f(&SNOWMAN),
    }
}

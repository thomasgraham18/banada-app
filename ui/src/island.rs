//! The Minecraft page's island: blocks in the look of the Minecraft sticker,
//! painted as shapes. It stands as far built as the download is, and it is
//! dug and built on for fun, with the game's own clicks: left breaks, right
//! places, middle picks. What was done stays until the page is left.
//!
//! Positions are the approved drawing's own points (`BOX` is what shows of
//! them); `View` puts them on the screen.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Painter, PointerButton, Pos2, Rect, Shape, Stroke, Vec2};

use crate::pal;

/// Half a tile across and down, and one block's height.
const HW: f32 = 47.0;
const HH: f32 = 24.0;
const CH: f32 = 34.0;
/// The back corner.
const ORIGIN: Pos2 = pos2(450.0, 205.0);
pub const SIDE: usize = 8;
/// How many blocks stand in each column (0: sea), row by row from the back.
const LAND: [[u8; SIDE]; SIDE] = [
    [0, 2, 3, 3, 2, 1, 0, 0],
    [2, 2, 2, 2, 2, 2, 2, 0],
    [3, 2, 2, 2, 2, 2, 2, 1],
    [3, 2, 2, 2, 2, 2, 2, 0],
    [2, 2, 2, 2, 2, 2, 2, 1],
    [2, 2, 2, 2, 2, 2, 1, 0],
    [1, 2, 2, 2, 2, 1, 0, 0],
    [0, 0, 1, 1, 0, 0, 0, 0],
];
/// The part of the drawing that shows.
pub const BOX: Rect = Rect { min: pos2(90.0, 15.0), max: pos2(810.0, 525.0) };
/// The column the first block is laid in, where the player's buddy stands.
const FIRST: (usize, usize) = (4, 5);
/// As high as a column may get.
const CAP: u8 = 7;
/// Seconds: a block falling into place, then giving a little.
const FALL: f64 = 0.33;
/// Seconds from a press until its block is down and heard.
const LANDS: f64 = 0.11;
const CHIP: f64 = 0.7;
const SHAKE: f64 = 0.55;
/// A button held acts again after the first, then after each next; sweeping
/// onto another column, no sooner than the last.
const FIRST_AGAIN: f64 = 0.42;
const AGAIN: f64 = 0.2;
const SWEEP: f64 = 0.09;

/// Where the drawing's points go: fitted into the middle of a place.
#[derive(Clone, Copy, Debug)]
pub struct View {
    origin: Pos2,
    pub k: f32,
}

impl View {
    pub fn fit(place: Rect) -> View {
        let k = (place.width() / BOX.width()).min(place.height() / BOX.height()).max(0.0);
        View { origin: place.center() - BOX.center().to_vec2() * k, k }
    }

    pub fn pos(self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.k
    }

    pub fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.pos(r.min), self.pos(r.max))
    }

    /// A screen position in the drawing's points.
    pub fn back(self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.k.max(f32::EPSILON)).to_pos2()
    }
}

/// The middle of the top of the block `high - 1` in column (x, y).
pub fn at(x: usize, y: usize, high: f32) -> Pos2 {
    let (x, y) = (x as f32, y as f32);
    ORIGIN + vec2((x - y) * HW, (x + y) * HH - high * CH)
}

/// One block: its column and how far up, from 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    pub x: usize,
    pub y: usize,
    pub level: u8,
}

/// Every block of the whole island, as it is built: around the first one,
/// bottom up.
pub fn order() -> Vec<Block> {
    let mut all: Vec<Block> = (0..SIDE)
        .flat_map(|y| (0..SIDE).flat_map(move |x| (0..LAND[y][x]).map(move |level| Block { x, y, level })))
        .collect();
    // The drawing's own order among equals: level, then back to front.
    all.sort_by_key(|b| (b.level, b.x + b.y, b.x));
    let far = |b: &Block| f32::from(b.level) * 9.0 + vec2(b.x as f32 - FIRST.0 as f32, b.y as f32 - FIRST.1 as f32).length();
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all
}

/// What a block is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Snow,
    Earth,
    Ice,
    Stone,
    Wood,
    Lamp,
}

impl Kind {
    /// Top, left side, right side.
    fn faces(self) -> [Color32; 3] {
        match self {
            Kind::Snow => [rgb(0xf3_f8ff), rgb(0xa8_735c), rgb(0x8a_5a4b)],
            Kind::Earth => [rgb(0xb9_8468), rgb(0xa8_735c), rgb(0x8a_5a4b)],
            Kind::Ice => [rgb(0xc9_f6ff), rgb(0x7f_d3ee), rgb(0x5c_b0db)],
            Kind::Stone => [rgb(0xc3_cbe6), rgb(0x8d_97bf), rgb(0x74_7eaa)],
            Kind::Wood => [rgb(0xe8_bd8d), rgb(0xa8_735c), rgb(0x8a_5a4b)],
            Kind::Lamp => [rgb(0xff_f0bf), rgb(0xff_c873), rgb(0xf2_a24f)],
        }
    }
}

#[derive(Clone, PartialEq, Eq, Default, Debug)]
struct Column {
    /// Laid by the download.
    base: u8,
    /// Of those, dug out.
    gone: u8,
    /// Put down on top of them by hand.
    put: Vec<Kind>,
}

impl Column {
    fn grown(&self) -> u8 {
        self.base.saturating_sub(self.gone)
    }
}

/// What the pointer is on: `dig` is the column under it, `put` the column a new
/// block would go on (the same one on a top, beside it on a side).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Aim {
    pub dig: Option<(usize, usize)>,
    pub put: Option<(usize, usize)>,
}

/// The island's blocks as they stand.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Land {
    cols: [[Column; SIDE]; SIDE],
    /// Blocks the download has laid.
    built: usize,
}

impl Land {
    /// `share` of the blocks built, at least the first.
    pub fn new(share: f32) -> Land {
        let mut land = Land::default();
        land.build(share);
        land
    }

    /// The download has come this far: lay the island's own blocks, under
    /// whatever was put down. A share that fell starts the island over.
    /// Returns the blocks to see come down; a great many at once just stand.
    pub fn build(&mut self, share: f32) -> Vec<Block> {
        let order = order();
        let count = ((order.len() as f32 * share.clamp(0.0, 1.0)).round() as usize).max(1);
        if count < self.built {
            *self = Land::default();
        }
        let quiet = self.built == 0 || count - self.built > 8;
        let mut fell = Vec::new();
        for b in &order[self.built..count] {
            let column = &mut self.cols[b.y][b.x];
            column.base = column.base.max(b.level + 1);
            if !quiet && column.grown() > 0 {
                fell.push(Block { level: column.grown() - 1, ..*b });
            }
        }
        self.built = count;
        fell
    }

    pub fn tall(&self, x: usize, y: usize) -> u8 {
        self.cols.get(y).and_then(|row| row.get(x)).map_or(0, |c| c.grown() + c.put.len() as u8)
    }

    pub fn blocks(&self) -> usize {
        self.heights().iter().flatten().map(|&h| usize::from(h)).sum()
    }

    fn heights(&self) -> [[u8; SIDE]; SIDE] {
        std::array::from_fn(|y| std::array::from_fn(|x| self.tall(x, y)))
    }

    /// What the block at `level` of column (x, y) is. Snow lies only on top,
    /// like it does out there.
    pub fn kind_at(&self, x: usize, y: usize, level: u8) -> Kind {
        let column = &self.cols[y][x];
        let grown = column.grown();
        let top = level + 1 == self.tall(x, y);
        match level.checked_sub(grown) {
            Some(n) => match column.put.get(usize::from(n)) {
                Some(Kind::Snow) if !top => Kind::Earth,
                Some(&kind) => kind,
                None => Kind::Snow,
            },
            None if LAND[y][x] == 1 => Kind::Ice,
            None if level == 0 => Kind::Stone,
            None if top => Kind::Snow,
            None => Kind::Earth,
        }
    }

    /// Where something in column (x, y) has its feet.
    pub fn stand(&self, x: usize, y: usize) -> Pos2 {
        at(x, y, f32::from(self.tall(x, y).max(1)))
    }

    /// Which block the drawing's point `p` is on, front ones first.
    pub fn target(&self, p: Pos2) -> Option<Aim> {
        for d in (0..2 * SIDE - 1).rev() {
            for x in (0..SIDE).rev() {
                let Some(y) = d.checked_sub(x).filter(|&y| y < SIDE) else { continue };
                let high = self.tall(x, y);
                if d > 12 && high == 0 {
                    continue;
                }
                let c = at(x, y, f32::from(high));
                if !inside(&hexagon(c, f32::from(high) * CH), p) {
                    continue;
                }
                let top = p.y - c.y <= HH * (1.0 - (p.x - c.x).abs() / HW);
                let side = if p.x < c.x { (x, y + 1) } else { (x + 1, y) };
                let put = if top { Some((x, y)) } else { (side.0 < SIDE && side.1 < SIDE).then_some(side) };
                return Some(Aim { dig: (high > 0).then_some((x, y)), put });
            }
        }
        None
    }

    /// May no more go on column (x, y)? Not beyond the front of the sea, not
    /// into the sign, and whoever stands there keeps their head in the picture.
    fn blocked(&self, (x, y): (usize, usize), things: &[Thing]) -> bool {
        if x >= SIDE || y >= SIDE || x + y > 12 {
            return true;
        }
        let high = self.tall(x, y) + 1;
        let head = things.iter().find(|t| (t.spot.x, t.spot.y) == (x, y)).map_or(HH, |t| t.spot.h + 30.0);
        high > CAP || at(x, y, f32::from(high)).y - head < BOX.top()
    }

    /// The columns that stand, back to front: the order they are painted in.
    fn columns(&self) -> Vec<(usize, usize, u8)> {
        let mut all: Vec<_> = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))).map(|(x, y)| (x, y, self.tall(x, y))).filter(|c| c.2 > 0).collect();
        all.sort_by_key(|&(x, y, _)| (x + y, x));
        all
    }
}

/// A column's outline: its top diamond drawn down by `deep`.
fn hexagon(c: Pos2, deep: f32) -> [Pos2; 6] {
    [
        c + vec2(0.0, -HH),
        c + vec2(HW, 0.0),
        c + vec2(HW, deep),
        c + vec2(0.0, HH + deep),
        c + vec2(-HW, deep),
        c + vec2(-HW, 0.0),
    ]
}

/// Inside a convex polygon that goes round clockwise on the screen.
fn inside(shape: &[Pos2], p: Pos2) -> bool {
    edges(shape).all(|(a, b)| cross(b - a, p - a) >= 0.0)
}

fn edges(shape: &[Pos2]) -> impl Iterator<Item = (Pos2, Pos2)> + '_ {
    (0..shape.len()).map(|i| (shape[i], shape[(i + 1) % shape.len()]))
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// The outline of convex shapes taken together: closed loops.
fn union(shapes: &[Vec<Pos2>]) -> Vec<Vec<Pos2>> {
    let mut parts: Vec<(Pos2, Pos2)> = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        for (a, b) in edges(shape) {
            // Looked at a hair outside, so that a side two shapes share is in.
            let out = vec2(b.y - a.y, a.x - b.x).normalized() * 0.05;
            let mut free = vec![(0.0_f32, 1.0_f32)];
            for (j, other) in shapes.iter().enumerate().filter(|(j, _)| *j != i) {
                // Where two sides lie along each other, the first shape's counts.
                let along = (j < i).then(|| within(other, a - out, b - out)).flatten();
                for (from, to) in [within(other, a + out, b + out), along].into_iter().flatten() {
                    free = free.into_iter().flat_map(|(f, t)| [(f, t.min(from)), (f.max(to), t)]).filter(|(f, t)| t - f > 0.01).collect();
                }
            }
            parts.extend(free.into_iter().map(|(f, t)| (a.lerp(b, f), a.lerp(b, t))));
        }
    }
    let mut loops = Vec::new();
    while let Some((start, mut end)) = parts.pop() {
        let mut round = vec![start];
        while end.distance(start) > 1.0 {
            round.push(end);
            let Some(next) = (0..parts.len()).min_by(|&i, &j| parts[i].0.distance(end).total_cmp(&parts[j].0.distance(end))) else { break };
            if parts[next].0.distance(end) > 1.0 {
                break;
            }
            end = parts.swap_remove(next).1;
        }
        // Points along a straight side only make the joins rough.
        let n = round.len();
        let corners: Vec<Pos2> = (0..n)
            .filter(|&i| cross(round[i] - round[(i + n - 1) % n], round[(i + 1) % n] - round[i]).abs() > 1.0)
            .map(|i| round[i])
            .collect();
        if corners.len() > 2 {
            loops.push(corners);
        }
    }
    loops
}

/// The part of the line a-b inside a convex shape, as shares of its length.
fn within(shape: &[Pos2], a: Pos2, b: Pos2) -> Option<(f32, f32)> {
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (p, q) in edges(shape) {
        let (at_a, at_b) = (cross(q - p, a - p), cross(q - p, b - p));
        match (at_a >= 0.0, at_b >= 0.0) {
            (false, false) => return None,
            (false, true) => from = from.max(at_a / (at_a - at_b)),
            (true, false) => to = to.min(at_a / (at_a - at_b)),
            (true, true) => {}
        }
    }
    (to - from > 0.001).then_some((from, to))
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const SEAM: Color32 = rgb(0x1d_2a5e);
/// The sea around it, lit a little.
const FOAM: Color32 = rgb(0x1e_3660);
/// The rim's glow while the server sleeps.
const ASLEEP: Color32 = rgb(0x6f_7fc0);

fn polygon(painter: &Painter, view: View, points: &[Pos2], fill: Color32) {
    painter.add(Shape::convex_polygon(points.iter().map(|&p| view.pos(p)).collect(), fill, Stroke::NONE));
}

fn round(painter: &Painter, view: View, loops: &[Vec<Pos2>], wide: f32, color: Color32) {
    for points in loops {
        painter.add(Shape::closed_line(points.iter().map(|&p| view.pos(p)).collect(), Stroke::new(wide * view.k, color)));
    }
}

fn line(painter: &Painter, view: View, points: &[Pos2], wide: f32, color: Color32) {
    painter.add(Shape::line(points.iter().map(|&p| view.pos(p)).collect(), Stroke::new(wide * view.k, color)));
}

/// The glow is rings around the rim, each wider and fainter. One wide line
/// would fold over itself in the island's notches.
const GLOW_FROM: f32 = 11.0;
const GLOW_STEP: f32 = 3.0;
const GLOW_ALPHA: [f32; 5] = [0.32, 0.23, 0.15, 0.09, 0.04];

type Heights = [[[u8; SIDE]; SIDE]; 2];

/// The island's outlines, worked out again only when a block comes or goes.
#[derive(Clone)]
struct Lines {
    rim: Vec<Vec<Pos2>>,
    foam: Vec<Vec<Pos2>>,
    glow: Vec<Vec<Vec<Pos2>>>,
}

impl Lines {
    /// Kept under `heights`: the columns as they are outlined, and as they stand.
    fn of(ctx: &egui::Context, heights: Heights, shapes: &[Vec<Pos2>], foam: &[Vec<Pos2>]) -> Arc<Lines> {
        let id = egui::Id::unique("island-lines");
        if let Some((_, lines)) = ctx.data(|d| d.get_temp::<(Heights, Arc<Lines>)>(id)).filter(|kept| kept.0 == heights) {
            return lines;
        }
        let glow = (0..GLOW_ALPHA.len()).map(|i| union(&shapes.iter().map(|s| grown(s, GLOW_FROM + i as f32 * GLOW_STEP)).collect::<Vec<_>>())).collect();
        let lines = Arc::new(Lines { rim: union(shapes), foam: union(foam), glow });
        ctx.data_mut(|d| d.insert_temp(id, (heights, lines.clone())));
        lines
    }
}

/// A `hexagon` with each side `by` further out.
fn grown(shape: &[Pos2], by: f32) -> Vec<Pos2> {
    let slope = HH / HW;
    let end = by * (1.0 + slope * slope).sqrt();
    let side = end - by * slope;
    [vec2(0.0, -end), vec2(by, -side), vec2(by, side), vec2(0.0, end), vec2(-by, side), vec2(-by, -side)].into_iter().zip(shape).map(|(out, &p)| p + out).collect()
}

/// A block, or a small one in the hand: the middle of its top at `c`.
fn cube(painter: &Painter, view: View, c: Pos2, kind: Kind, (size, width): (f32, f32), lit: bool) {
    let [mut up, left, right] = kind.faces();
    if lit {
        up = pal::cyan();
    }
    let p = |x: f32, y: f32| c + vec2(x, y) * size;
    let [n, e, s, w] = [p(0.0, -HH), p(HW, 0.0), p(0.0, HH), p(-HW, 0.0)];
    let down = vec2(0.0, CH * size);
    polygon(painter, view, &[w, s, s + down, w + down], left);
    polygon(painter, view, &[s, e, e + down, s + down], right);
    polygon(painter, view, &[n, e, s, w], up);
    let mark = |points: &[Pos2], wide: f32, color: Color32| line(painter, view, points, wide * size, color);
    match kind {
        // The snow hangs over the edge in steps: how far down each step's two
        // ends reach under the middle.
        Kind::Snow => {
            for (side, color) in [(-1.0, rgb(0xdb_eafe)), (1.0, rgb(0xb9_d4f6))] {
                let edge = |d: f32| p(side * d, HH - d * HH / HW);
                for (from, to, a, b) in [(0.0, 12.0, 36.0, 30.0), (12.0, 24.0, 36.0, 30.0), (24.0, 36.0, 23.0, 17.0), (36.0, HW, 25.0, 8.0)] {
                    polygon(painter, view, &[edge(from), edge(to), p(side * to, b), p(side * from, a)], color);
                }
            }
        }
        Kind::Ice => {
            mark(&[p(-18.0, 1.0), p(-2.0, -7.0)], 3.0, Color32::WHITE);
            mark(&[p(2.0, 7.0), p(14.0, 1.0)], 3.0, Color32::WHITE);
        }
        Kind::Wood => {
            mark(&[p(0.0, -13.0), p(25.0, 0.0), p(0.0, 13.0), p(-25.0, 0.0), p(0.0, -13.0)], 2.6, rgb(0xc0_8b5f));
            let grain = Color32::from_rgba_unmultiplied(0x6f, 0x46, 0x3a, 0x88);
            for (x, y, long) in [(-32.0, 14.0, 18.0), (-16.0, 24.0, 20.0), (14.0, 24.0, 14.0), (31.0, 18.0, 20.0)] {
                mark(&[p(x, y), p(x, y + long)], 3.0, grain);
            }
        }
        Kind::Lamp => {
            for side in [-1.0, 1.0] {
                mark(&[p(side * 36.0, 14.0), p(side * 11.0, 27.0), p(side * 11.0, 46.0), p(side * 36.0, 33.0), p(side * 36.0, 14.0)], 3.0, rgb(0xff_f4cf));
            }
        }
        Kind::Earth | Kind::Stone => {}
    }
    round(painter, view, &[vec![w, n, e, e + down, s + down, w + down]], width, SEAM);
    line(painter, view, &[w, s, e], width, SEAM);
    line(painter, view, &[s, s + down], width, SEAM);
}

/// Warm light round a point, fading to nothing.
pub fn halo(painter: &Painter, view: View, at: Pos2, radius: f32, alpha: f32) {
    const AROUND: u32 = 32;
    let warm = Color32::from_rgb(255, 184, 96);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(view.pos(at), warm.gamma_multiply(alpha));
    for i in 0..AROUND {
        let turn = i as f32 / AROUND as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(view.pos(at + vec2(turn.cos(), turn.sin()) * radius), Color32::TRANSPARENT);
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % AROUND);
    }
    painter.add(Shape::mesh(mesh));
}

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

    /// The middle of the ground it stands on, `high` blocks up.
    pub fn ground(&self, high: f32) -> Pos2 {
        at(self.x, self.y, high)
    }

    /// Where its picture goes, `high` blocks up: standing on the bottom middle
    /// of this.
    pub fn place(&self, high: f32) -> Rect {
        let foot = self.ground(high) + vec2(0.0, self.dy);
        Rect::from_min_max(foot - vec2(self.w / 2.0, self.h), foot + vec2(self.w / 2.0, 0.0))
    }

    /// Where the pointer is on the thing itself. Its feet and the tile round
    /// them belong to the block.
    pub fn body(&self, land: &Land) -> Rect {
        let c = land.stand(self.x, self.y);
        Rect::from_min_max(c - vec2(self.w * 0.32, self.h * 0.92), c + vec2(self.w * 0.32, -12.0))
    }

    /// Its shadow, `wide` across in the drawing.
    pub fn shadow(&self, painter: &Painter, view: View, high: f32, wide: f32) {
        let c = view.pos(self.ground(high) + vec2(0.0, 4.0));
        let color = Color32::from_rgba_unmultiplied(0x24, 0x35, 0x6f, 82);
        painter.add(Shape::ellipse_filled(c, vec2(wide * 0.36, wide * 0.11) * view.k, color));
    }
}

/// Something on the island as the pointer meets it: who, where, and the block
/// a tree or fire gives.
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    pub who: String,
    pub spot: Spot,
    pub gives: Option<Kind>,
}

/// A sound to make, `after` seconds from now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heard {
    /// Broken out; else put down or picked.
    pub dug: bool,
    pub kind: Kind,
    pub after: f64,
    /// The blocks already under it: the higher, the higher it sounds.
    pub high: u8,
    /// Where across the island: -1 is all the way left, 1 right.
    pub pan: f32,
}

/// How far to the side something at `x` (the drawing's points) is heard.
fn pan(x: f32) -> f32 {
    ((x - 450.0) / 500.0).clamp(-0.6, 0.6)
}

/// A chip flying off a dug block.
#[derive(Clone, Copy, Debug)]
struct Chip {
    at: Pos2,
    by: Vec2,
    color: Color32,
    born: f64,
}

/// A button held down on the island.
#[derive(Clone, Copy, Debug)]
struct Held {
    right: bool,
    aim: Option<Aim>,
    since: f64,
    wait: f64,
}

/// Someone riding their column up and down.
#[derive(Debug)]
struct Rider {
    who: String,
    high: f32,
    speed: f32,
}

/// The island in play: its blocks, what is in the hand and what is moving.
/// Kept in memory only, for as long as the page is shown.
#[derive(Default)]
pub struct Isle {
    pub land: Land,
    pub hand: Option<Kind>,
    /// Picked with the middle button: it stays, whatever is broken after.
    picked: bool,
    used: bool,
    held: Option<Held>,
    falls: Vec<(Block, f64)>,
    chips: Vec<Chip>,
    /// Where a block went into the sea, and when.
    rings: Vec<(Pos2, f64)>,
    shakes: Vec<(String, f64)>,
    riders: Vec<Rider>,
    /// egui's pass the page was last drawn in, and the time.
    pass: u64,
    last: f64,
}

impl Isle {
    /// The page is drawn in egui's pass `pass`. If it missed one, it was left
    /// meanwhile, and the island is new again.
    pub fn visit(&mut self, pass: u64) {
        if pass > self.pass + 1 {
            *self = Isle::default();
        }
        self.pass = pass;
    }

    /// The download has come this far (see `Land::build`). `moves`: blocks
    /// are seen to fall.
    pub fn build(&mut self, share: f32, now: f64, moves: bool) {
        let count = ((order().len() as f32 * share.clamp(0.0, 1.0)).round() as usize).max(1);
        if count < self.land.built {
            *self = Isle { pass: self.pass, last: self.last, ..Isle::default() };
        }
        let fell = self.land.build(share);
        if moves {
            self.falls.extend(fell.into_iter().map(|b| (b, now)));
        } else {
            (self.falls, self.chips, self.rings, self.shakes) = Default::default();
        }
        self.falls.retain(|f| now - f.1 < FALL);
        self.chips.retain(|c| now - c.born < CHIP);
        self.rings.retain(|r| now - r.1 < CHIP);
        self.shakes.retain(|s| now - s.1 < SHAKE);
    }

    /// Is anything still moving?
    pub fn moving(&self) -> bool {
        !(self.falls.is_empty() && self.chips.is_empty() && self.rings.is_empty() && self.shakes.is_empty())
    }

    pub fn shake(&mut self, who: &str, now: f64) {
        self.shakes.retain(|s| s.0 != who);
        self.shakes.push((who.to_owned(), now));
    }

    /// How far into its shake `who` is, 0 to 1.
    pub fn shaken(&self, who: &str, now: f64) -> Option<f32> {
        self.shakes.iter().find(|s| s.0 == who).map(|s| ((now - s.1) / SHAKE) as f32).filter(|t| *t < 1.0)
    }

    /// How high each of `things` is this frame: on its block, or on the way
    /// there on a little spring. The flag: some are still on the way.
    pub fn settle(&mut self, things: &[Thing], now: f64, moves: bool) -> (Vec<f32>, bool) {
        let d = (((now - self.last) / 0.016) as f32).clamp(0.0, 3.0);
        self.last = now;
        self.riders.retain(|r| things.iter().any(|t| t.who == r.who));
        let mut moving = false;
        let highs = things
            .iter()
            .map(|thing| {
                let ground = f32::from(self.land.tall(thing.spot.x, thing.spot.y).max(1));
                let n = self.riders.iter().position(|r| r.who == thing.who).unwrap_or_else(|| {
                    self.riders.push(Rider { who: thing.who.clone(), high: ground, speed: 0.0 });
                    self.riders.len() - 1
                });
                let rider = &mut self.riders[n];
                rider.speed = (rider.speed + (ground - rider.high) * 0.16 * d) * 0.74_f32.powf(d);
                rider.high += rider.speed * d;
                if !moves || (ground - rider.high).abs() < 0.004 && rider.speed.abs() < 0.004 {
                    (rider.high, rider.speed) = (ground, 0.0);
                } else {
                    moving = true;
                }
                rider.high
            })
            .collect();
        (highs, moving)
    }

    /// The thing whose body is under the pointer, the front one first. A tall
    /// column in front hides it.
    pub fn over(&self, p: Pos2, things: &[Thing]) -> Option<usize> {
        let ahead = self.land.target(p).and_then(|a| a.dig).filter(|&(x, y)| self.land.tall(x, y) > 2);
        (0..things.len())
            .filter(|&n| {
                let s = things[n].spot;
                s.body(&self.land).contains(p) && ahead.is_none_or(|(x, y)| x + y <= s.x + s.y)
            })
            .max_by_key(|&n| things[n].spot.x + things[n].spot.y)
    }

    /// The column whose top lights up: the one a left click would break.
    pub fn lit(&self, p: Pos2, things: &[Thing]) -> Option<(usize, usize)> {
        self.land.target(p).and_then(|a| a.dig).filter(|_| self.over(p, things).is_none())
    }

    /// Would a click at `p` do something?
    pub fn clickable(&self, p: Pos2, things: &[Thing]) -> bool {
        self.over(p, things).is_some() || self.land.target(p).is_some_and(|a| a.dig.is_some() || a.put.is_some())
    }

    fn burst(&mut self, from: Pos2, color: Color32, pieces: u8, born: f64, moves: bool) {
        if moves {
            self.chips.extend((0..pieces).map(|i| Chip {
                at: from,
                by: vec2((f32::from(i) - f32::from(pieces - 1) / 2.0) * 17.0, f32::from(u16::from(i) * 37 % 60) - 30.0),
                color: if i % 3 == 0 { pal::cyan() } else { color },
                born,
            }));
        }
    }

    fn dig(&mut self, (x, y): (usize, usize), things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let high = self.land.tall(x, y);
        let who = things.iter().find(|t| (t.spot.x, t.spot.y) == (x, y));
        // Nobody's last block is taken from under them.
        if high == 0 || high == 1 && who.is_some() {
            if let Some(who) = who.filter(|_| moves) {
                self.shake(&who.who, now);
            }
            return None;
        }
        let kind = self.land.kind_at(x, y, high - 1);
        let column = &mut self.land.cols[y][x];
        if column.put.pop().is_none() {
            column.gone += 1;
        }
        self.falls.retain(|f| (f.0.x, f.0.y, f.0.level) != (x, y, high - 1));
        self.burst(at(x, y, f32::from(high)), kind.faces()[0], 9, now, moves);
        Some(Heard { dug: true, kind, after: 0.0, high: 0, pan: pan(at(x, y, 0.0).x) })
    }

    fn put(&mut self, (x, y): (usize, usize), kind: Kind, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        if self.land.blocked((x, y), things) {
            return None;
        }
        let level = self.land.tall(x, y);
        self.land.cols[y][x].put.push(kind);
        let after = if moves { LANDS } else { 0.0 };
        if moves {
            self.falls.push((Block { x, y, level }, now));
            let foot = at(x, y, f32::from(level) + 1.0) + vec2(0.0, CH);
            if level == 0 {
                self.rings.push((foot, now + after));
            } else {
                self.burst(foot, rgb(0xdb_eafe), 5, now + after, moves);
            }
        }
        Some(Heard { dug: false, kind, after, high: level, pan: pan(at(x, y, 0.0).x) })
    }

    /// One break or one block down, at what is aimed at.
    fn act(&mut self, aim: Option<Aim>, right: bool, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        self.used = true;
        let aim = aim?;
        if right {
            let kind = *self.hand.get_or_insert(Kind::Snow);
            self.put(aim.put?, kind, things, now, moves)
        } else {
            let heard = self.dig(aim.dig?, things, now, moves)?;
            if !self.picked {
                self.hand = Some(heard.kind);
            }
            Some(heard)
        }
    }

    /// What the middle button takes from `p`: that very block, or what a tree
    /// or fire gives.
    fn pick(&mut self, p: Pos2, things: &[Thing]) -> Option<Heard> {
        let kind = match self.over(p, things) {
            Some(n) => things[n].gives,
            None => self.land.target(p).and_then(|a| a.dig).map(|(x, y)| {
                let high = self.land.tall(x, y);
                let c = at(x, y, f32::from(high));
                let down = p.y - c.y - HH * (1.0 - (p.x - c.x).abs() / HW);
                let under = (down / CH).floor().max(0.0) as u8;
                self.land.kind_at(x, y, (high - 1).saturating_sub(under))
            }),
        }?;
        (self.hand, self.used, self.picked) = (Some(kind), true, true);
        Some(Heard { dug: false, kind, after: 0.0, high: 0, pan: pan(p.x) })
    }

    /// A button goes down at `p` (the drawing's points).
    pub fn press(&mut self, button: PointerButton, p: Pos2, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let right = match button {
            PointerButton::Primary => false,
            PointerButton::Secondary => true,
            PointerButton::Middle => return self.pick(p, things),
            _ => return None,
        };
        if let Some(n) = self.over(p, things) {
            let Thing { who, spot, gives } = &things[n];
            if moves {
                self.shake(who, now);
            }
            let kind = (*gives).filter(|_| !right)?;
            let c = self.land.stand(spot.x, spot.y);
            self.burst(c - vec2(0.0, spot.h * 0.6), if kind == Kind::Lamp { rgb(0xff_c24f) } else { rgb(0xf3_f8ff) }, 9, now, moves);
            if !self.picked {
                (self.hand, self.used) = (Some(kind), true);
            }
            // A soft rustle, whatever it gives.
            let kind = if kind == Kind::Lamp { Kind::Earth } else { Kind::Snow };
            return Some(Heard { dug: true, kind, after: 0.0, high: 0, pan: pan(c.x) });
        }
        let heard = self.act(self.land.target(p), right, things, now, moves);
        self.held = Some(Held { right, aim: self.land.target(p), since: now, wait: FIRST_AGAIN });
        heard
    }

    /// Every frame: a button still down acts again, and sweeping onto another
    /// column acts there. `down`: whether the left or (true) right one is.
    pub fn hold(&mut self, p: Option<Pos2>, down: impl Fn(bool) -> bool, things: &[Thing], now: f64, moves: bool) -> Option<Heard> {
        let held = self.held.filter(|h| down(h.right));
        self.held = held;
        let (held, p) = (held?, p?);
        let aim = self.land.target(p);
        let swept = aim != held.aim && now - held.since > SWEEP && self.over(p, things).is_none();
        if !swept && now - held.since < held.wait {
            return None;
        }
        let heard = self.act(if swept { aim } else { held.aim }, held.right, things, now, moves);
        self.held = Some(Held { aim: self.land.target(p), since: now, wait: if swept { FIRST_AGAIN } else { AGAIN }, ..held });
        heard
    }

    /// Seconds until a held button acts again.
    pub fn again_in(&self, now: f64) -> Option<f64> {
        self.held.map(|h| (h.wait - (now - h.since)).max(0.0))
    }

    /// How far above its place a falling block is (below it: it gives).
    fn fallen(&self, block: Block, now: f64) -> f32 {
        let Some(born) = self.falls.iter().find(|f| f.0 == block).map(|f| f.1) else { return 0.0 };
        let t = (now - born) as f32 * 1000.0;
        if t < 130.0 {
            -60.0 * (1.0 - (t / 130.0).powi(2))
        } else if t < 330.0 {
            5.0 * ((t - 130.0) / 200.0 * std::f32::consts::PI).sin()
        } else {
            0.0
        }
    }

    /// The island and what stands on it. `awake`: its rim glows mint; else a
    /// dull blue. `lit`: the column whose top lights up. Blocks from the third
    /// level up and `things` hide each other, back to front: `thing` draws one.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, painter: &Painter, view: View, now: f64, awake: bool, lit: Option<(usize, usize)>, things: &[Thing], mut thing: impl FnMut(usize)) {
        let columns = self.land.columns();
        let foam: Vec<Vec<Pos2>> = columns
            .iter()
            .map(|&(x, y, _)| {
                let c = at(x, y, 0.0);
                vec![c + vec2(0.0, -HH - 12.0), c + vec2(HW + 24.0, 0.0), c + vec2(0.0, HH + 12.0), c + vec2(-HW - 24.0, 0.0)]
            })
            .collect();
        // The outline waits for a block to land before it takes it in.
        let mut outlined = self.land.heights();
        for &(x, y, _) in &columns {
            while outlined[y][x] > 0 && self.fallen(Block { x, y, level: outlined[y][x] - 1 }, now) < 0.0 {
                outlined[y][x] -= 1;
            }
        }
        let shapes: Vec<Vec<Pos2>> = columns
            .iter()
            .filter(|&&(x, y, _)| outlined[y][x] > 0)
            .map(|&(x, y, _)| hexagon(at(x, y, f32::from(outlined[y][x])), f32::from(outlined[y][x]) * CH).to_vec())
            .collect();
        let lines = Lines::of(painter.ctx(), [outlined, self.land.heights()], &shapes, &foam);
        round(painter, view, &lines.foam, 6.0, FOAM.gamma_multiply(0.7));
        for shape in &foam {
            polygon(painter, view, shape, FOAM);
        }
        let glow = if awake { pal::mint() } else { ASLEEP };
        if awake {
            let strength = crate::look().glow;
            for (ring, alpha) in lines.glow.iter().zip(GLOW_ALPHA) {
                round(painter, view, ring, GLOW_STEP, glow.gamma_multiply(alpha * strength));
            }
        }
        round(painter, view, &lines.rim, 19.0, glow);
        round(painter, view, &lines.rim, 10.0, SEAM);
        for shape in &shapes {
            polygon(painter, view, shape, SEAM);
        }
        let mut lamps = Vec::new();
        let mut block = |x: usize, y: usize, level: u8| {
            let c = at(x, y, f32::from(level) + 1.0) + vec2(0.0, self.fallen(Block { x, y, level }, now));
            let kind = self.land.kind_at(x, y, level);
            cube(painter, view, c, kind, (1.0, 2.2), lit == Some((x, y)) && level + 1 == self.land.tall(x, y));
            if kind == Kind::Lamp {
                lamps.push(c + vec2(0.0, 12.0));
            }
        };
        for &(x, y, high) in &columns {
            for level in 0..high.min(2) {
                block(x, y, level);
            }
        }
        // (how near, the block or else the thing's number)
        let mut items: Vec<(f32, Result<Block, usize>)> = columns
            .iter()
            .flat_map(|&(x, y, high)| (2..high).map(move |level| ((x + y) as f32 + f32::from(level) * 0.01, Ok(Block { x, y, level }))))
            .chain(things.iter().enumerate().map(|(n, t)| ((t.spot.x + t.spot.y) as f32 + 0.5, Err(n))))
            .collect();
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, item) in items {
            match item {
                Ok(b) => block(b.x, b.y, b.level),
                Err(n) => thing(n),
            }
        }
        for at in lamps {
            halo(painter, view, at, 130.0, 0.26);
        }
        for &(c, born) in self.rings.iter().filter(|r| r.1 <= now) {
            let t = ((now - born) / CHIP).clamp(0.0, 1.0) as f32;
            let radius = vec2(14.0 + 50.0 * t, 7.0 + 25.0 * t) * view.k;
            painter.add(Shape::ellipse_stroke(view.pos(c), radius, Stroke::new(3.0 * view.k, pal::cyan().gamma_multiply(1.0 - t))));
        }
        for chip in self.chips.iter().filter(|c| c.born <= now) {
            let t = ((now - chip.born) / CHIP).clamp(0.0, 1.0) as f32;
            let c = view.pos(chip.at + chip.by * t + vec2(0.0, 90.0 * t * t));
            let turn = eframe::egui::emath::Rot2::from_angle(3.5 * t);
            let half = 5.5 * view.k;
            let corners = [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)];
            let alpha = 1.0 - t * t;
            painter.add(Shape::convex_polygon(
                corners.map(|v| c + turn * v).to_vec(),
                chip.color.gamma_multiply(alpha),
                Stroke::new(2.0 * view.k, SEAM.gamma_multiply(alpha)),
            ));
        }
    }

    /// The block in the hand, small beside the pointer, once the island has
    /// been used.
    pub fn paint_hand(&self, painter: &Painter, view: View, p: Pos2) {
        let Some(kind) = self.hand.filter(|_| self.used) else { return };
        const SIZE: f32 = 0.42;
        let c = p + vec2(34.0, 20.0);
        let shade = Color32::from_rgba_unmultiplied(0x05, 0x08, 0x18, 34);
        let outline = hexagon(c, CH).map(|q| c + (q - c) * SIZE);
        for grow in [9.0, 6.0, 3.0] {
            let out: Vec<Pos2> = outline.iter().map(|&q| q + (q - (c + vec2(0.0, CH * SIZE / 2.0))).normalized() * grow).collect();
            polygon(painter, view, &out, shade);
        }
        cube(painter, view, c, kind, (SIZE, 1.8), false);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::PointerButton::{Middle, Primary, Secondary};

    use super::*;

    const WHOLE: usize = 96;

    fn whole() -> Isle {
        let mut isle = Isle::default();
        isle.build(1.0, 0.0, false);
        isle
    }

    /// The middle of a column's top, to point at.
    fn top(isle: &Isle, x: usize, y: usize) -> Pos2 {
        at(x, y, f32::from(isle.land.tall(x, y)))
    }

    /// One press and let go.
    fn click(isle: &mut Isle, button: PointerButton, p: Pos2, things: &[Thing]) -> Option<Heard> {
        let heard = isle.press(button, p, things, 1.0, false);
        isle.hold(None, |_| false, things, 1.0, false);
        heard
    }

    fn tap(isle: &mut Isle, button: PointerButton, (x, y): (usize, usize), things: &[Thing]) -> Option<Heard> {
        let p = top(isle, x, y);
        click(isle, button, p, things)
    }

    fn standing(x: usize, y: usize) -> Vec<Thing> {
        vec![Thing { who: "Jo".into(), spot: Spot::new(x, y, 118.0, 128.0), gives: None }]
    }

    #[test]
    fn built_around_the_first_block_from_the_bottom() {
        let order = order();
        assert_eq!(order.len(), WHOLE);
        assert_eq!(order[0], Block { x: 4, y: 5, level: 0 });
        // No block is laid before the one under it.
        for (i, b) in order.iter().enumerate().filter(|(_, b)| b.level > 0) {
            assert!(order[..i].contains(&Block { level: b.level - 1, ..*b }), "{b:?}");
        }
    }

    #[test]
    fn as_much_stands_as_is_built() {
        assert_eq!(Land::new(0.0).blocks(), 1);
        assert_eq!(Land::new(0.02).blocks(), 2);
        assert_eq!(Land::new(0.5).blocks(), WHOLE / 2);
        let whole = Land::new(1.0);
        assert_eq!(whole.blocks(), WHOLE);
        assert!((0..SIDE).all(|y| (0..SIDE).all(|x| whole.tall(x, y) == LAND[y][x])));
        let mut land = Land::default();
        let mut last = 0;
        for share in 0..=20 {
            land.build(share as f32 / 20.0);
            assert!(land.blocks() >= last);
            last = land.blocks();
        }
        // A few at a time are seen to come down; a great leap just stands.
        let mut land = Land::new(0.5);
        assert_eq!(land.build(0.53).len(), 3);
        assert!(land.build(1.0).is_empty());
    }

    #[test]
    fn left_breaks_and_the_hand_takes_it_until_one_is_picked() {
        let mut isle = whole();
        let heard = tap(&mut isle, Primary, (4, 4), &[]).unwrap();
        assert_eq!((heard.dug, heard.kind, isle.land.tall(4, 4), isle.hand), (true, Kind::Snow, 1, Some(Kind::Snow)));
        tap(&mut isle, Primary, (4, 6), &[]);
        tap(&mut isle, Primary, (4, 6), &[]);
        assert_eq!((isle.land.tall(4, 6), isle.hand), (0, Some(Kind::Stone)));
        // Picked: it stays in the hand.
        tap(&mut isle, Middle, (2, 7), &[]);
        assert_eq!(isle.hand, Some(Kind::Ice));
        tap(&mut isle, Primary, (5, 3), &[]);
        assert_eq!(isle.hand, Some(Kind::Ice));
        // A side's own level is what is picked.
        click(&mut isle, Middle, at(1, 6, 2.0) + vec2(-20.0, 50.0), &[]);
        assert_eq!(isle.hand, Some(Kind::Stone));
    }

    #[test]
    fn right_places_on_a_top_and_beside_a_side() {
        let mut isle = whole();
        tap(&mut isle, Secondary, (4, 4), &[]);
        assert_eq!((isle.land.tall(4, 4), isle.hand), (3, Some(Kind::Snow)));
        // The left face of (4, 6) is toward (4, 7), the right one of (7, 4) toward the sea's edge.
        click(&mut isle, Secondary, at(4, 6, 2.0) + vec2(-20.0, 30.0), &[]);
        assert_eq!(isle.land.tall(4, 7), 1);
        click(&mut isle, Secondary, at(3, 7, 1.0) + vec2(20.0, 30.0), &[]);
        assert_eq!(isle.land.tall(4, 7), 2);
        assert_eq!(click(&mut isle, Secondary, at(7, 4, 1.0) + vec2(20.0, 30.0), &[]), None, "off the island's grid");
    }

    #[test]
    fn snow_turns_to_earth_under_another() {
        let mut isle = whole();
        tap(&mut isle, Secondary, (4, 4), &[]);
        assert_eq!((isle.land.kind_at(4, 4, 1), isle.land.kind_at(4, 4, 2)), (Kind::Earth, Kind::Snow));
        tap(&mut isle, Secondary, (4, 4), &[]);
        assert_eq!((isle.land.kind_at(4, 4, 2), isle.land.kind_at(4, 4, 3)), (Kind::Earth, Kind::Snow));
    }

    #[test]
    fn a_column_gets_no_higher_than_fits() {
        let mut isle = whole();
        for _ in 0..12 {
            tap(&mut isle, Secondary, (4, 4), &[]);
        }
        assert_eq!(isle.land.tall(4, 4), CAP);
        // The back corner reaches the top of the drawing sooner.
        for _ in 0..12 {
            tap(&mut isle, Secondary, (1, 0), &[]);
        }
        assert!(isle.land.tall(1, 0) < CAP);
        // Whoever stands there keeps their head in the picture.
        let jo = standing(3, 3);
        for _ in 0..12 {
            let c = at(3, 3, f32::from(isle.land.tall(3, 3)));
            let aim = isle.land.target(c);
            isle.act(aim, true, &jo, 1.0, false);
        }
        assert!(at(3, 3, f32::from(isle.land.tall(3, 3))).y - jo[0].spot.h - 30.0 >= BOX.top());
        assert!(isle.land.tall(3, 3) < CAP);
        assert!(isle.land.blocked((7, 6), &[]), "beyond the front of the sea");
    }

    #[test]
    fn nobody_loses_the_last_block_under_them() {
        let mut isle = whole();
        let jo = standing(5, 1);
        for _ in 0..3 {
            isle.act(Some(Aim { dig: Some((5, 1)), put: None }), false, &jo, 1.0, true);
        }
        assert_eq!(isle.land.tall(5, 1), 1);
        assert!(isle.shaken("Jo", 1.1).is_some());
    }

    #[test]
    fn the_download_grows_under_what_was_put_and_dug_stays_dug() {
        let mut isle = Isle::default();
        isle.build(0.02, 0.0, false);
        let jo = [];
        tap(&mut isle, Secondary, (4, 5), &jo);
        assert_eq!((isle.land.tall(4, 5), isle.land.kind_at(4, 5, 1)), (2, Kind::Snow));
        isle.build(1.0, 0.0, false);
        assert_eq!((isle.land.tall(4, 5), isle.land.kind_at(4, 5, 1), isle.land.kind_at(4, 5, 2)), (3, Kind::Earth, Kind::Snow));
        tap(&mut isle, Primary, (2, 2), &jo);
        isle.build(1.0, 600.0, false);
        assert_eq!(isle.land.tall(2, 2), 1, "it does not come back");
    }

    #[test]
    fn a_new_island_after_leaving_or_when_the_download_starts_over() {
        let mut isle = Isle::default();
        isle.visit(10);
        isle.build(1.0, 0.0, false);
        tap(&mut isle, Secondary, (4, 4), &[]);
        isle.visit(11);
        assert_eq!(isle.land.tall(4, 4), 3);
        isle.build(0.5, 0.0, false);
        assert_eq!((isle.land.blocks(), isle.hand), (WHOLE / 2, None));
        tap(&mut isle, Secondary, (4, 5), &[]);
        isle.visit(13);
        assert_eq!((isle.land.blocks(), isle.hand), (0, None));
    }

    #[test]
    fn held_it_repeats_and_sweeping_acts_on_the_next() {
        let mut isle = whole();
        let p = top(&isle, 4, 4);
        isle.press(Secondary, p, &[], 0.0, false);
        let down = |right: bool| right;
        assert_eq!(isle.hold(Some(p), down, &[], 0.05, false), None);
        // The new block has come up under the pointer: that is no sweep.
        assert_eq!(isle.hold(Some(p), down, &[], 0.3, false), None);
        assert!(isle.hold(Some(p), down, &[], 0.43, false).is_some());
        assert_eq!(isle.hold(Some(p), down, &[], 0.55, false), None);
        assert!(isle.hold(Some(p), down, &[], 0.64, false).is_some());
        let (next, before) = (top(&isle, 2, 6), isle.land.tall(2, 6));
        assert_eq!(isle.hold(Some(next), down, &[], 0.7, false), None);
        assert!(isle.hold(Some(next), down, &[], 0.75, false).is_some());
        assert_eq!(isle.land.tall(2, 6), before + 1);
        assert_eq!(isle.hold(Some(next), |_| false, &[], 5.0, false), None);
        assert_eq!(isle.again_in(5.0), None);
    }

    #[test]
    fn a_tree_gives_wood_and_a_tower_hides_what_is_behind_it() {
        let mut isle = whole();
        let tree = vec![Thing { who: "great".into(), spot: Spot::new(3, 0, 100.0, 140.0), gives: Some(Kind::Wood) }];
        let body = tree[0].spot.body(&isle.land).center();
        assert_eq!(isle.over(body, &tree), Some(0));
        let heard = click(&mut isle, Primary, body, &tree).unwrap();
        assert_eq!((heard.kind, isle.hand, isle.land.blocks()), (Kind::Snow, Some(Kind::Wood), WHOLE));
        for _ in 0..5 {
            let (x, y) = (4, 1);
            let c = at(x, y, f32::from(isle.land.tall(x, y)));
            let aim = isle.land.target(c);
            isle.act(aim, true, &tree, 1.0, false);
        }
        assert_eq!(isle.over(body, &tree), None);
    }

    #[test]
    fn the_pointer_finds_the_top_and_the_side_it_is_on() {
        let land = Land::new(1.0);
        for (x, y) in [(4, 4), (2, 0), (3, 7), (7, 4)] {
            assert_eq!(land.target(land.stand(x, y)).unwrap().dig, Some((x, y)));
        }
        // A taller column in front hides the one behind it.
        assert_eq!(land.target(land.stand(1, 0)).unwrap().dig, Some((2, 0)));
        assert_eq!(land.target(at(4, 6, 1.0) + vec2(-20.0, 30.0)), Some(Aim { dig: Some((4, 6)), put: Some((4, 7)) }));
        // Sea takes a block too.
        assert_eq!(land.target(at(0, 7, 0.0)).unwrap().put, Some((0, 7)));
        assert_eq!(land.target(pos2(100.0, 20.0)), None);
    }

    #[test]
    fn the_outline_goes_round_everything_once() {
        let square = |x: f32, y: f32| vec![pos2(x, y), pos2(x + 10.0, y), pos2(x + 10.0, y + 10.0), pos2(x, y + 10.0)];
        // Side by side and overlapping: one loop of four corners.
        for other in [square(10.0, 0.0), square(5.0, 0.0)] {
            let loops = union(&[square(0.0, 0.0), other]);
            assert_eq!(loops.len(), 1);
            assert_eq!(loops[0].len(), 4, "{loops:?}");
        }
        assert_eq!(union(&[square(0.0, 0.0), square(40.0, 0.0)]).len(), 2);
        let land = Land::new(1.0);
        let shapes: Vec<_> = land.columns().iter().map(|&(x, y, h)| hexagon(at(x, y, f32::from(h)), f32::from(h) * CH).to_vec()).collect();
        assert_eq!(union(&shapes).len(), 1);
    }

    #[test]
    fn the_drawing_is_fitted_into_its_place() {
        let view = View::fit(Rect::from_min_size(pos2(100.0, 0.0), vec2(1440.0, 1020.0)));
        assert_eq!(view.k, 2.0);
        assert_eq!(view.pos(BOX.min), pos2(100.0, 0.0));
        assert_eq!(view.back(view.pos(pos2(300.0, 200.0))), pos2(300.0, 200.0));
    }
}

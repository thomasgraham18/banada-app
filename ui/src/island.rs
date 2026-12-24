//! The Minecraft page's island: blocks in the look of the Minecraft sticker,
//! painted as shapes. It stands as far built as the download is, and a block
//! may be dug out for fun (it comes back).
//!
//! Positions are the approved drawing's own points (`BOX` is what shows of
//! them); `View` puts them on the screen.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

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
/// Dug blocks come back this long after the last one.
const BACK: f64 = 5.0;
const CHIP: f64 = 0.7;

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
fn at(x: f32, y: f32, high: f32) -> Pos2 {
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

/// The island as it stands: how high each column is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Land {
    tall: [[u8; SIDE]; SIDE],
}

impl Land {
    /// `share` of the blocks built (at least the first), less those `dug`.
    pub fn new(share: f32, dug: &[(usize, usize)]) -> Land {
        let order = order();
        let count = ((order.len() as f32 * share.clamp(0.0, 1.0)).round() as usize).max(1);
        let mut tall = [[0u8; SIDE]; SIDE];
        for b in order.iter().take(count) {
            tall[b.y][b.x] = tall[b.y][b.x].max(b.level + 1);
        }
        for &(x, y) in dug {
            if tall[y][x] > 1 || LAND[y][x] == 1 {
                tall[y][x] = LAND[y][x] - 1;
            }
        }
        Land { tall }
    }

    pub fn tall(&self, x: usize, y: usize) -> u8 {
        self.tall.get(y).and_then(|row| row.get(x)).copied().unwrap_or(0)
    }

    pub fn blocks(&self) -> usize {
        self.tall.iter().flatten().map(|&h| usize::from(h)).sum()
    }

    /// Where something in column (x, y), whole or part way, has its feet.
    pub fn stand(&self, x: f32, y: f32) -> Pos2 {
        let high = self.tall(x.round() as usize, y.round() as usize).max(1);
        at(x, y, f32::from(high))
    }

    /// The columns that stand, back to front: the order they are painted in.
    fn columns(&self) -> Vec<(usize, usize, u8)> {
        let mut all: Vec<_> = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))).map(|(x, y)| (x, y, self.tall[y][x])).filter(|c| c.2 > 0).collect();
        all.sort_by_key(|&(x, y, _)| (x + y, x));
        all
    }

    /// The column whose top block the drawing's point `p` is on.
    pub fn pointed(&self, p: Pos2) -> Option<(usize, usize)> {
        for &(x, y, high) in self.columns().iter().rev() {
            for level in (0..high).rev() {
                let c = at(x as f32, y as f32, f32::from(level) + 1.0);
                if inside(&hexagon(c, CH), p) {
                    return (level + 1 == high).then_some((x, y));
                }
            }
        }
        None
    }

    /// The top of column (x, y), to hover and click.
    pub fn top(&self, (x, y): (usize, usize)) -> Rect {
        let c = at(x as f32, y as f32, f32::from(self.tall(x, y)));
        Rect::from_center_size(c, vec2(2.0 * HW, 2.0 * HH))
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

/// Top, left side, right side.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Snow,
    Earth,
    Ice,
    Stone,
}

impl Kind {
    fn of(x: usize, y: usize, level: u8, top: bool) -> Kind {
        match () {
            _ if LAND[y][x] == 1 => Kind::Ice,
            _ if level == 0 => Kind::Stone,
            _ if top => Kind::Snow,
            _ => Kind::Earth,
        }
    }

    fn faces(self) -> [Color32; 3] {
        match self {
            Kind::Snow => [rgb(0xf3_f8ff), rgb(0xa8_735c), rgb(0x8a_5a4b)],
            Kind::Earth => [rgb(0xb9_8468), rgb(0xa8_735c), rgb(0x8a_5a4b)],
            Kind::Ice => [rgb(0xc9_f6ff), rgb(0x7f_d3ee), rgb(0x5c_b0db)],
            Kind::Stone => [rgb(0xc3_cbe6), rgb(0x8d_97bf), rgb(0x74_7eaa)],
        }
    }
}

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

/// The island's outlines, worked out again only when a block comes or goes.
#[derive(Clone)]
struct Lines {
    rim: Vec<Vec<Pos2>>,
    foam: Vec<Vec<Pos2>>,
    glow: Vec<Vec<Vec<Pos2>>>,
}

impl Lines {
    fn of(ctx: &egui::Context, land: &Land, shapes: &[Vec<Pos2>], foam: &[Vec<Pos2>]) -> Arc<Lines> {
        let id = egui::Id::unique("island-lines");
        if let Some((_, lines)) = ctx.data(|d| d.get_temp::<(Land, Arc<Lines>)>(id)).filter(|kept| kept.0 == *land) {
            return lines;
        }
        let glow = (0..GLOW_ALPHA.len()).map(|i| union(&shapes.iter().map(|s| grown(s, GLOW_FROM + i as f32 * GLOW_STEP)).collect::<Vec<_>>())).collect();
        let lines = Arc::new(Lines { rim: union(shapes), foam: union(foam), glow });
        ctx.data_mut(|d| d.insert_temp(id, (land.clone(), lines.clone())));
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

/// The island itself. `awake`: its rim glows mint; else a dull blue. `lit`:
/// the column whose top lights up under the pointer.
pub fn paint(painter: &Painter, view: View, land: &Land, awake: bool, lit: Option<(usize, usize)>) {
    let columns = land.columns();
    let shapes: Vec<Vec<Pos2>> = columns.iter().map(|&(x, y, h)| hexagon(at(x as f32, y as f32, f32::from(h)), f32::from(h) * CH).to_vec()).collect();
    let foam: Vec<Vec<Pos2>> = columns
        .iter()
        .map(|&(x, y, _)| {
            let c = at(x as f32, y as f32, 0.0);
            vec![c + vec2(0.0, -HH - 12.0), c + vec2(HW + 24.0, 0.0), c + vec2(0.0, HH + 12.0), c + vec2(-HW - 24.0, 0.0)]
        })
        .collect();
    let lines = Lines::of(painter.ctx(), land, &shapes, &foam);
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
    for (x, y, high) in columns {
        for level in 0..high {
            cube(painter, view, x, y, level, level + 1 == high, lit == Some((x, y)));
        }
    }
}

fn cube(painter: &Painter, view: View, x: usize, y: usize, level: u8, top: bool, lit: bool) {
    let c = at(x as f32, y as f32, f32::from(level) + 1.0);
    let kind = Kind::of(x, y, level, top);
    let [mut up, left, right] = kind.faces();
    if top && lit {
        up = pal::cyan();
    }
    let [n, e, s, w] = [c + vec2(0.0, -HH), c + vec2(HW, 0.0), c + vec2(0.0, HH), c + vec2(-HW, 0.0)];
    let down = vec2(0.0, CH);
    polygon(painter, view, &[w, s, s + down, w + down], left);
    polygon(painter, view, &[s, e, e + down, s + down], right);
    polygon(painter, view, &[n, e, s, w], up);
    if kind == Kind::Snow {
        // The snow hangs over the edge in steps: how far down each step's two
        // ends reach under the middle.
        for (side, color) in [(-1.0, rgb(0xdb_eafe)), (1.0, rgb(0xb9_d4f6))] {
            let edge = |d: f32| c + vec2(side * d, HH - d * HH / HW);
            for (from, to, a, b) in [(0.0, 12.0, 36.0, 30.0), (12.0, 24.0, 36.0, 30.0), (24.0, 36.0, 23.0, 17.0), (36.0, HW, 25.0, 8.0)] {
                polygon(painter, view, &[edge(from), edge(to), c + vec2(side * to, b), c + vec2(side * from, a)], color);
            }
        }
    }
    if kind == Kind::Ice {
        for (from, by) in [(vec2(-18.0, 1.0), vec2(16.0, -8.0)), (vec2(2.0, 7.0), vec2(12.0, -6.0))] {
            line(painter, view, &[c + from, c + from + by], 3.0, Color32::WHITE);
        }
    }
    round(painter, view, &[vec![w, n, e, e + down, s + down, w + down]], 2.2, SEAM);
    line(painter, view, &[w, s, e], 2.2, SEAM);
    line(painter, view, &[s, s + down], 2.2, SEAM);
}

/// Something that stands on the island: in which column (part way is between
/// two), how large in the drawing, how far its picture reaches under its
/// column's middle, and how much of the island has to stand for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub from: f32,
}

impl Spot {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Spot {
        Spot { x, y, w, h, dy: 10.0, from: 0.0 }
    }

    pub const fn low(self, dy: f32) -> Spot {
        Spot { dy, ..self }
    }

    pub const fn from(self, share: f32) -> Spot {
        Spot { from: share, ..self }
    }

    /// Where its picture goes: standing on the bottom middle of this.
    pub fn place(&self, land: &Land) -> Rect {
        let foot = land.stand(self.x, self.y) + vec2(0.0, self.dy);
        Rect::from_min_max(foot - vec2(self.w / 2.0, self.h), foot + vec2(self.w / 2.0, 0.0))
    }

    pub fn shadow(&self, painter: &Painter, view: View, land: &Land) {
        let c = view.pos(land.stand(self.x, self.y) + vec2(0.0, 4.0));
        let color = Color32::from_rgba_unmultiplied(0x24, 0x35, 0x6f, 82);
        painter.add(Shape::ellipse_filled(c, vec2(self.w * 0.36, self.w * 0.11) * view.k, color));
    }

    /// Where its name goes: the top of it with the whole island built.
    pub fn name_at(&self) -> Pos2 {
        let spot = self.place(&Land::new(1.0, &[]));
        pos2(spot.center().x, spot.top())
    }

    /// Does it stand on column (x, y)? A big thing covers its neighbours too.
    pub fn covers(&self, (x, y): (usize, usize)) -> bool {
        let near = if self.w > 200.0 { 1.6 } else { 0.6 };
        (self.x - x as f32).abs() < near && (self.y - y as f32).abs() < near
    }
}

/// A chip flying off a dug block.
#[derive(Clone, Copy, Debug)]
struct Chip {
    at: Pos2,
    by: Vec2,
    color: Color32,
    born: f64,
}

/// The blocks dug out, for as long as they stay out. Kept in memory only.
#[derive(Default)]
pub struct Digs {
    out: Vec<(usize, usize)>,
    last: f64,
    chips: Vec<Chip>,
}

impl Digs {
    /// Dig column (x, y)'s top block out of `land` at `now` seconds. `chips`:
    /// with the pieces flying.
    pub fn dig(&mut self, land: &Land, (x, y): (usize, usize), now: f64, chips: bool) {
        let high = land.tall(x, y);
        if high == 0 || self.out.contains(&(x, y)) {
            return;
        }
        self.out.push((x, y));
        self.last = now;
        if chips {
            let color = Kind::of(x, y, high - 1, true).faces()[0];
            let from = at(x as f32, y as f32, f32::from(high));
            self.chips.extend((0..9).map(|i| Chip {
                at: from,
                by: vec2((i as f32 - 4.0) * 17.0, 50.0 + ((i * 37) % 60) as f32),
                color: if i % 3 == 0 { pal::cyan() } else { color },
                born: now,
            }));
        }
    }

    /// What is out at `now`.
    pub fn out(&mut self, now: f64) -> &[(usize, usize)] {
        if now - self.last >= BACK {
            self.out.clear();
        }
        self.chips.retain(|c| now - c.born < CHIP);
        &self.out
    }

    /// Seconds until the blocks are back, while any are out.
    pub fn back_in(&self, now: f64) -> Option<f64> {
        (!self.out.is_empty()).then(|| (BACK - (now - self.last)).max(0.0))
    }

    /// Draw the flying chips. True while any fly.
    pub fn paint(&self, painter: &Painter, view: View, now: f64) -> bool {
        for chip in &self.chips {
            let t = ((now - chip.born) / CHIP).clamp(0.0, 1.0) as f32;
            let c = view.pos(chip.at + chip.by * t * t);
            let turn = eframe::egui::emath::Rot2::from_angle(t * t * 3.5);
            let half = 5.5 * view.k;
            let corners = [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)];
            let alpha = 1.0 - t * t;
            painter.add(Shape::convex_polygon(
                corners.map(|v| c + turn * v).to_vec(),
                chip.color.gamma_multiply(alpha),
                Stroke::new(2.0 * view.k, SEAM.gamma_multiply(alpha)),
            ));
        }
        !self.chips.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: usize = 96;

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
        assert_eq!(Land::new(0.0, &[]).blocks(), 1);
        assert_eq!(Land::new(0.02, &[]).blocks(), 2);
        assert_eq!(Land::new(0.5, &[]).blocks(), WHOLE / 2);
        let whole = Land::new(1.0, &[]);
        assert_eq!(whole.blocks(), WHOLE);
        assert!((0..SIDE).all(|y| (0..SIDE).all(|x| whole.tall(x, y) == LAND[y][x])));
        let mut last = 0;
        for share in 0..=20 {
            let now = Land::new(share as f32 / 20.0, &[]).blocks();
            assert!(now >= last);
            last = now;
        }
    }

    #[test]
    fn a_dug_column_loses_its_top_block_and_gets_it_back() {
        let mut digs = Digs::default();
        let whole = Land::new(1.0, &[]);
        digs.dig(&whole, (4, 4), 1.0, true);
        digs.dig(&whole, (0, 6), 2.0, false);
        digs.dig(&whole, (0, 0), 2.0, true);
        assert_eq!(digs.out(3.0), [(4, 4), (0, 6)], "the sea can't be dug");
        let land = Land::new(1.0, digs.out(3.0));
        assert_eq!((land.tall(4, 4), land.tall(0, 6)), (1, 0));
        assert_eq!(digs.back_in(3.0), Some(4.0));
        assert!(digs.out(6.9).len() == 2 && digs.out(7.0).is_empty());
        assert_eq!(digs.back_in(8.0), None);
    }

    #[test]
    fn the_pointer_finds_the_top_it_is_on() {
        let land = Land::new(1.0, &[]);
        for (x, y) in [(4, 4), (2, 0), (3, 7), (7, 4)] {
            assert_eq!(land.pointed(land.top((x, y)).center()), Some((x, y)));
        }
        // A taller column in front hides the one behind it.
        assert_eq!(land.pointed(land.top((1, 0)).center()), Some((2, 0)));
        // The side of a block with another on it is no top.
        assert_eq!(land.pointed(at(4.0, 6.0, 1.0) + vec2(-20.0, 30.0)), None);
        assert_eq!(land.pointed(pos2(100.0, 20.0)), None);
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
        let land = Land::new(1.0, &[]);
        let shapes: Vec<_> = land.columns().iter().map(|&(x, y, h)| hexagon(at(x as f32, y as f32, f32::from(h)), f32::from(h) * CH).to_vec()).collect();
        assert_eq!(union(&shapes).len(), 1);
    }

    #[test]
    fn the_drawing_is_fitted_into_its_place() {
        let view = View::fit(Rect::from_min_size(pos2(100.0, 0.0), vec2(1440.0, 1020.0)));
        assert_eq!(view.k, 2.0);
        assert_eq!(view.pos(BOX.min), pos2(100.0, 0.0));
        assert_eq!(view.back(view.pos(pos2(300.0, 200.0))), pos2(300.0, 200.0));
    }

    #[test]
    fn a_big_thing_covers_more_ground() {
        assert!(Spot::new(2.0, 2.3, 262.0, 168.0).covers((3, 1)));
        assert!(!Spot::new(2.0, 2.0, 90.0, 80.0).covers((3, 2)));
        assert!(Spot::new(3.7, 3.7, 86.0, 80.0).covers((4, 4)));
    }
}

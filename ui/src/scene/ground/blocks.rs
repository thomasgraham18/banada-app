//! The drawer of the scenery: worlds of cubes seen by a level camera, each
//! cube's edges lit where its shape turns and hardly where it goes on, as the
//! things that stand in the village are drawn. It works on the processor, a
//! band of rows at a time and at twice the size, so it needs no window.

use std::{collections::HashMap, ops::Range};

pub type Rgb = [f32; 3];

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// How a cube is painted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paint {
    pub line: Rgb,
    pub base: Rgb,
    /// The top's own colour; else the base.
    pub top: Rgb,
    /// How light the front and the sides are, a share of the base.
    pub front: f32,
    pub side: f32,
    /// How strong a line is where the shape turns outwards, between two cubes
    /// of the same family, and between two families.
    pub turn: f32,
    pub same: f32,
    pub other: f32,
    pub family: u8,
    pub glow: f32,
}

/// A line where the shape turns inwards.
const INNER: f32 = 0.5;

/// A level camera whose picture is slid up or down (so uprights stay upright):
/// what is at depth `z` is `FOCUS / z` large.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    /// The middle and the horizon, in map units.
    pub x: f64,
    pub horizon: f64,
    /// How high it is over the ground.
    pub eye: f64,
    pub haze: Rgb,
    /// Where the haze begins and is all there is.
    pub haze_from: f64,
    pub haze_to: f64,
    /// How thick the lines are.
    pub thick: f32,
}

pub const FOCUS: f64 = 2877.0;

type At = [i32; 3];

/// Cubes of one size, on a grid: right, up and away.
pub struct World {
    pub size: f64,
    cubes: HashMap<At, Paint>,
}

/// One visible side of a cube.
#[derive(Clone, Copy)]
struct Face {
    at: At,
    side: Side,
    base: Rgb,
    line: Rgb,
    /// How strong the lines at its left (or near), right (far), low (near)
    /// and high (far) edges are.
    edges: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Top,
    Front,
    Left,
    Right,
}

impl World {
    pub fn new(size: f64) -> World {
        World { size, cubes: HashMap::new() }
    }

    pub fn put(&mut self, x: i32, y: i32, z: i32, paint: Paint) {
        self.cubes.insert([x, y, z], paint);
    }

    fn faces(&self) -> Vec<Face> {
        const SIDES: [(Side, At, At, At); 4] = [
            (Side::Top, [0, 1, 0], [1, 0, 0], [0, 0, 1]),
            (Side::Front, [0, 0, -1], [1, 0, 0], [0, 1, 0]),
            (Side::Right, [1, 0, 0], [0, 0, 1], [0, 1, 0]),
            (Side::Left, [-1, 0, 0], [0, 0, 1], [0, 1, 0]),
        ];
        let add = |a: At, b: At| -> At { std::array::from_fn(|i| a[i] + b[i]) };
        let mut faces = Vec::new();
        for (&at, paint) in &self.cubes {
            for (side, out, a, b) in SIDES {
                // Only the side towards the middle is seen.
                let away = (side == Side::Right && at[0] > 0) || (side == Side::Left && at[0] + 1 < 0);
                if away || self.cubes.contains_key(&add(at, out)) {
                    continue;
                }
                let edge = |to: At| {
                    let next = add(at, to);
                    if self.cubes.contains_key(&add(next, out)) {
                        return INNER;
                    }
                    match self.cubes.get(&next) {
                        None => paint.turn,
                        Some(p) if p.family == paint.family => paint.same,
                        Some(_) => paint.other,
                    }
                };
                let edges = [edge(a.map(|v| -v)), edge(a), edge(b.map(|v| -v)), edge(b)];
                let (base, line) = match side {
                    Side::Top => (paint.top, paint.line),
                    Side::Front => (paint.base.map(|v| v * paint.front), paint.line.map(|v| v * 0.86)),
                    _ => (paint.base.map(|v| v * paint.side), paint.line.map(|v| v * 0.86)),
                };
                faces.push(Face { at, side, base: base.map(|v| v * (1.0 + paint.glow)), line, edges });
            }
        }
        // Far before near, outer before inner, low before high.
        faces.sort_unstable_by_key(|f| (-f.at[2], -(2 * f.at[0] + 1).abs(), f.at[0], f.at[1], f.side as u8));
        faces
    }
}

/// Flat water out to the horizon: rows of tiles as deep as they are wide.
pub struct Water {
    pub tile: f64,
    /// The first row's number, and each row: its first tile's number and what
    /// each tile is painted.
    pub first: i32,
    pub rows: Vec<(i32, Vec<u8>)>,
    pub paints: [Rgb; 3],
    pub lines: [Rgb; 3],
}

/// Something flat in the sky: a star, a cloud's block, a block of the sun.
#[derive(Clone, Copy)]
pub struct Tile {
    pub at: [f64; 2],
    pub size: [f64; 2],
    pub color: Rgb,
    pub opacity: f32,
}

/// A round light, strongest in its middle.
pub struct Glow {
    pub at: [f64; 2],
    pub radius: f64,
    pub color: Rgb,
    pub opacity: f32,
}

pub struct Sky {
    /// How far down (a share of `foot`), and the colour there.
    pub stops: Vec<(f32, Rgb)>,
    pub foot: f64,
    pub glows: Vec<Glow>,
    pub tiles: Vec<Tile>,
}

pub struct Scene {
    pub sky: Sky,
    pub water: Option<Water>,
    pub far: World,
    pub far_camera: Camera,
    pub near: World,
    pub near_camera: Camera,
    /// How much its lights spill over.
    pub bloom: f32,
}

/// Dots drawn for one of the picture's, each way.
const FINE: usize = 2;
/// Rows of the picture that are drawn together.
const BAND: usize = 48;

/// What the picture shows: map units from `left` and from 0, `unit` pixels
/// each.
#[derive(Clone, Copy)]
struct View {
    left: f64,
    /// Fine dots to a map unit.
    unit: f64,
    /// Fine dots in a line's width.
    dot: f32,
    wide: usize,
}

struct Band<'a> {
    view: View,
    rows: Range<usize>,
    dots: &'a mut [Rgb],
}

fn step(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A side's colour at a point: `d`, how many dots it is from each edge.
#[inline]
fn shade(base: Rgb, line: Rgb, edges: &[f32; 4], d: [f32; 4], size: f32, dot: f32, w: f32) -> Rgb {
    let (mut hi, mut lo) = (0.0f32, 0.0f32);
    for i in 0..4 {
        if edges[i] > 0.5 {
            if d[i] < w * 10.0 {
                let glow = (-(d[i] - w).max(0.0) / (w * 2.2)).exp() * 0.22;
                hi = hi.max((1.0 - step(w - 0.5, w + 0.5, d[i])).max(glow) * edges[i]);
            }
        } else if d[i] < w + 1.0 {
            lo = lo.max((1.0 - step(w * 0.55 - 0.5, w * 0.55 + 0.5, d[i])) * edges[i]);
        }
    }
    let near = (size / (dot * 7.0)).clamp(0.25, 1.0);
    let c = mix(base, line, lo * near);
    mix(c, line, hi * (0.55 + 0.45 * near))
}

impl Band<'_> {
    /// The dots from `from` to `to` in map units along x, and a row's middle.
    fn across(&self, from: f64, to: f64) -> Range<usize> {
        let dot = |x: f64| (((x - self.view.left) * self.view.unit - 0.5).ceil().max(0.0) as usize).min(self.view.wide);
        dot(from)..dot(to)
    }

    fn down(&self, from: f64, to: f64) -> Range<usize> {
        let row = |y: f64| ((y * self.view.unit - 0.5).ceil().max(0.0) as usize).clamp(self.rows.start, self.rows.end);
        row(from)..row(to)
    }

    fn y(&self, row: usize) -> f64 {
        (row as f64 + 0.5) / self.view.unit
    }

    fn x(&self, column: usize) -> f64 {
        (column as f64 + 0.5) / self.view.unit + self.view.left
    }

    fn row(&mut self, row: usize) -> &mut [Rgb] {
        let from = (row - self.rows.start) * self.view.wide;
        &mut self.dots[from..from + self.view.wide]
    }

    fn sky(&mut self, sky: &Sky) {
        for row in self.rows.clone() {
            let y = self.y(row);
            let down = (y / sky.foot) as f32;
            let color = match sky.stops.iter().position(|s| s.0 > down) {
                None => sky.stops[sky.stops.len() - 1].1,
                Some(0) => sky.stops[0].1,
                Some(i) => {
                    let (a, b) = (sky.stops[i - 1], sky.stops[i]);
                    mix(a.1, b.1, (down - a.0) / (b.0 - a.0))
                }
            };
            self.row(row).fill(color);
            for glow in &sky.glows {
                let dy = y - glow.at[1];
                if dy.abs() >= glow.radius || y > sky.foot {
                    continue;
                }
                let columns = self.across(glow.at[0] - glow.radius, glow.at[0] + glow.radius);
                for column in columns {
                    let far = (self.x(column) - glow.at[0]).hypot(dy) / glow.radius;
                    let dots = self.row(row);
                    dots[column] = mix(dots[column], glow.color, glow.opacity * (1.0 - far.min(1.0)) as f32);
                }
            }
        }
        for tile in &sky.tiles {
            let columns = self.across(tile.at[0], tile.at[0] + tile.size[0]);
            for row in self.down(tile.at[1], tile.at[1] + tile.size[1]) {
                for dot in &mut self.row(row)[columns.clone()] {
                    *dot = mix(*dot, tile.color, tile.opacity);
                }
            }
        }
    }

    fn water(&mut self, water: &Water, camera: &Camera) {
        const FAINT: [f32; 4] = [0.1; 4];
        let w = self.view.dot * camera.thick;
        let to = camera.horizon + FOCUS * camera.eye / (f64::from(water.first) * water.tile);
        for row in self.down(camera.horizon, to) {
            let under = self.y(row) - camera.horizon;
            let z = FOCUS * camera.eye / under;
            let away = z / water.tile;
            let Some((first, tiles)) = usize::try_from(away as i32 - water.first).ok().and_then(|i| water.rows.get(i)) else { continue };
            let v = away.fract() as f32;
            let high = (z / under / self.view.unit / water.tile) as f32;
            let haze = haze(camera, z);
            for column in 0..self.view.wide {
                let from = self.x(column) - camera.x;
                let across = from * z / FOCUS / water.tile;
                let tile = across.floor();
                let Some(&kind) = usize::try_from(tile as i32 - first).ok().and_then(|i| tiles.get(i)) else { continue };
                let u = (across - tile) as f32;
                let wide = (z / FOCUS / self.view.unit / water.tile) as f32 + (from / FOCUS).abs() as f32 * high;
                let d = [u / wide, (1.0 - u) / wide, v / high, (1.0 - v) / high];
                let kind = usize::from(kind);
                let c = shade(water.paints[kind], water.lines[kind], &FAINT, d, 1.0 / wide.max(high), self.view.dot, w);
                self.row(row)[column] = mix(c, camera.haze, haze);
            }
        }
    }

    fn cubes(&mut self, faces: &[Face], size: f64, camera: &Camera) {
        for face in faces {
            let [x0, y0, z0] = face.at.map(|v| f64::from(v) * size);
            match face.side {
                Side::Top => self.top(face, [x0, y0 + size, z0], size, camera),
                Side::Front => self.front(face, [x0, y0, z0], size, camera),
                Side::Left => self.side(face, [x0, y0, z0], size, camera),
                Side::Right => self.side(face, [x0 + size, y0, z0], size, camera),
            }
        }
    }

    fn top(&mut self, face: &Face, [x, y, z0]: [f64; 3], size: f64, camera: &Camera) {
        let over = camera.eye - y;
        if over <= 0.0 {
            return;
        }
        let w = self.view.dot * camera.thick;
        let at = |z: f64| camera.horizon + FOCUS * over / z;
        for row in self.down(at(z0 + size), at(z0)) {
            let under = self.y(row) - camera.horizon;
            let z = FOCUS * over / under;
            let v = (((z - z0) / size) as f32).clamp(0.0, 1.0);
            let high = (z / under / self.view.unit / size) as f32;
            let haze = haze(camera, z);
            let by = z / FOCUS / self.view.unit / size;
            for column in self.across(camera.x + FOCUS * x / z, camera.x + FOCUS * (x + size) / z) {
                let from = self.x(column) - camera.x;
                let u = (((from * z / FOCUS - x) / size) as f32).clamp(0.0, 1.0);
                let wide = by as f32 + (from / FOCUS).abs() as f32 * high;
                let d = [u / wide, (1.0 - u) / wide, v / high, (1.0 - v) / high];
                let c = shade(face.base, face.line, &face.edges, d, 1.0 / wide.max(high), self.view.dot, w);
                self.row(row)[column] = mix(c, camera.haze, haze);
            }
        }
    }

    fn front(&mut self, face: &Face, [x, y, z]: [f64; 3], size: f64, camera: &Camera) {
        let w = self.view.dot * camera.thick;
        let scale = FOCUS / z;
        let (left, foot) = (camera.x + x * scale, camera.horizon + (camera.eye - y) * scale);
        let dots = size * scale * self.view.unit;
        let haze = haze(camera, z);
        for row in self.down(foot - size * scale, foot) {
            let v = ((foot - self.y(row)) * self.view.unit) as f32;
            for column in self.across(left, left + size * scale) {
                let u = ((self.x(column) - left) * self.view.unit) as f32;
                let d = [u, dots as f32 - u, v, dots as f32 - v];
                let c = shade(face.base, face.line, &face.edges, d, dots as f32, self.view.dot, w);
                self.row(row)[column] = mix(c, camera.haze, haze);
            }
        }
    }

    fn side(&mut self, face: &Face, [x, y, z0]: [f64; 3], size: f64, camera: &Camera) {
        if x == 0.0 {
            return;
        }
        let w = self.view.dot * camera.thick;
        let at = |z: f64| camera.x + FOCUS * x / z;
        let (near, far) = (at(z0), at(z0 + size));
        for column in self.across(near.min(far), near.max(far)) {
            let from = self.x(column) - camera.x;
            let z = FOCUS * x / from;
            let scale = FOCUS / z;
            let foot = camera.horizon + (camera.eye - y) * scale;
            let u = (((z - z0) / size) as f32).clamp(0.0, 1.0);
            let wide = ((z / from).abs() / self.view.unit / size) as f32;
            let tall = (1.0 / scale / self.view.unit / size) as f32;
            let haze = haze(camera, z);
            for row in self.down(foot - size * scale, foot) {
                let v = (((foot - self.y(row)) / scale / size) as f32).clamp(0.0, 1.0);
                let high = tall + ((self.y(row) - camera.horizon) / FOCUS).abs() as f32 * wide;
                let d = [u / wide, (1.0 - u) / wide, v / high, (1.0 - v) / high];
                let c = shade(face.base, face.line, &face.edges, d, 1.0 / wide.max(high), self.view.dot, w);
                self.row(row)[column] = mix(c, camera.haze, haze);
            }
        }
    }
}

fn haze(camera: &Camera, z: f64) -> f32 {
    ((z - camera.haze_from) / (camera.haze_to - camera.haze_from)).clamp(0.0, 1.0) as f32
}

/// The picture of `scene`, `left` map units and on, `wide` of them over the
/// picture's width: RGBA, row by row.
pub fn draw(scene: &Scene, left: f64, wide: f64, [w, h]: [usize; 2]) -> Vec<u8> {
    let view = View {
        left,
        unit: (w * FINE) as f64 / wide,
        dot: FINE as f32 * (w as f32 / 1920.0).max(0.7),
        wide: w * FINE,
    };
    let (far, near) = (scene.far.faces(), scene.near.faces());
    let mut out = vec![255u8; w * h * 4];
    let bands = std::sync::Mutex::new(out.chunks_mut(BAND * w * 4).enumerate());
    // One processor is left for the window.
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1)).clamp(1, 8);
    std::thread::scope(|s| {
        for _ in 0..hands {
            s.spawn(|| {
                let mut dots = vec![[0.0; 3]; BAND * FINE * view.wide];
                loop {
                    let Some((i, rows)) = bands.lock().ok().and_then(|mut b| b.next()) else { return };
                    let tall = rows.len() / (w * 4);
                    let from = i * BAND * FINE;
                    let mut band = Band { view, rows: from..from + tall * FINE, dots: &mut dots[..tall * FINE * view.wide] };
                    band.sky(&scene.sky);
                    if let Some(water) = &scene.water {
                        band.water(water, &scene.far_camera);
                    }
                    band.cubes(&far, scene.far.size, &scene.far_camera);
                    band.cubes(&near, scene.near.size, &scene.near_camera);
                    smaller(band.dots, rows, w);
                }
            });
        }
    });
    bloom(&mut out, [w, h], scene.bloom);
    out
}

/// `FINE` by `FINE` dots become one pixel.
fn smaller(dots: &[Rgb], rows: &mut [u8], w: usize) {
    for (y, row) in rows.chunks_exact_mut(w * 4).enumerate() {
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut sum = [0.0; 3];
            for fy in 0..FINE {
                for fx in 0..FINE {
                    let dot = dots[(y * FINE + fy) * w * FINE + x * FINE + fx];
                    sum = std::array::from_fn(|i| sum[i] + dot[i].min(1.0));
                }
            }
            for i in 0..3 {
                pixel[i] = (sum[i] / (FINE * FINE) as f32 * 255.0).round() as u8;
            }
        }
    }
}

/// The bright parts' light, blurred and laid over the picture.
fn bloom(out: &mut [u8], [w, h]: [usize; 2], strength: f32) {
    const PART: usize = 4;
    let (sw, sh) = (w.div_ceil(PART), h.div_ceil(PART));
    let mut light = vec![[0.0f32; 3]; sw * sh];
    for (i, cell) in light.iter_mut().enumerate() {
        let (x0, y0) = (i % sw * PART, i / sw * PART);
        let mut sum = [0.0; 3];
        let mut n = 0.0;
        for y in y0..(y0 + PART).min(h) {
            for x in x0..(x0 + PART).min(w) {
                let p = &out[(y * w + x) * 4..][..3];
                sum = std::array::from_fn(|c| sum[c] + f32::from(p[c]) / 255.0);
                n += 1.0;
            }
        }
        *cell = sum.map(|v| ((v / n * 0.8 - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0));
    }
    let mut spare = light.clone();
    for _ in 0..3 {
        blur(&light, &mut spare, sw, sh, 1);
        blur(&spare, &mut light, sh, sw, sw);
    }
    let at = |x: usize, y: usize| light[y.min(sh - 1) * sw + x.min(sw - 1)];
    for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
        let fy = ((y as f32 + 0.5) / PART as f32 - 0.5).max(0.0);
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let fx = ((x as f32 + 0.5) / PART as f32 - 0.5).max(0.0);
            let (ix, iy) = (fx as usize, fy as usize);
            let (tx, ty) = (fx.fract(), fy.fract());
            let c = mix(mix(at(ix, iy), at(ix + 1, iy), tx), mix(at(ix, iy + 1), at(ix + 1, iy + 1), tx), ty);
            for i in 0..3 {
                pixel[i] = (f32::from(pixel[i]) + c[i] * strength * 255.0).min(255.0) as u8;
            }
        }
    }
}

/// Each cell the mean of the seven around it, along lines of `len` cells that
/// lie `step` apart (1: rows; the row's length: columns).
fn blur(from: &[Rgb], to: &mut [Rgb], len: usize, lines: usize, step: usize) {
    const REACH: isize = 3;
    for line in 0..lines {
        let start = if step == 1 { line * len } else { line };
        let cell = |i: isize| from[start + i.clamp(0, len as isize - 1) as usize * step];
        let mut sum = [0.0; 3];
        for i in -REACH..=REACH {
            sum = std::array::from_fn(|c| sum[c] + cell(i)[c]);
        }
        for i in 0..len as isize {
            to[start + i as usize * step] = sum.map(|v| v / (2 * REACH + 1) as f32);
            let (new, old) = (cell(i + REACH + 1), cell(i - REACH));
            sum = std::array::from_fn(|c| sum[c] + new[c] - old[c]);
        }
    }
}

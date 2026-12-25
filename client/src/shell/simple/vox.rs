//! Neon blocks in true perspective: a camera, sets of same-size blocks, and
//! the pen that puts them into one mesh, back to front.

use std::collections::HashMap;

use eframe::egui::{epaint::Mesh, pos2, Color32, Pos2, Rect, Vec2};

pub type V3 = [f32; 3];

pub const CYAN: Color32 = Color32::from_rgb(0x7f, 0xf0, 0xff);
pub const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xc2);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb3, 0x6b);
pub const VIOLET: Color32 = Color32::from_rgb(0xb4, 0x9c, 0xff);
pub const BLUE: Color32 = Color32::from_rgb(0x6f, 0xb1, 0xff);
pub const WARM: Color32 = Color32::from_rgb(0xff, 0xf3, 0xe0);
pub const LINE: Color32 = Color32::from_rgb(0x5d, 0x67, 0x92);
/// For drawings in blocks outside this screen.
pub const CORAL: Color32 = Color32::from_rgb(0xff, 0x8a, 0x7a);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x6f, 0xb5);
pub const GOLD: Color32 = Color32::from_rgb(0xff, 0xd1, 0x66);
pub const WOOD: Color32 = Color32::from_rgb(0xe0, 0x92, 0x5a);
pub const ICE: Color32 = Color32::from_rgb(0xa9, 0xe4, 0xff);
pub const SNOW: Color32 = Color32::from_rgb(0xf2, 0xf7, 0xff);
pub const GROUND: Color32 = Color32::from_rgb(7, 11, 31);

/// Always the same numbers for the same seed, 0 to 1.
pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        let t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f32 / 4_294_967_296.0
    }
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V3) -> V3 {
    let long = dot(a, a).sqrt();
    a.map(|v| v / long)
}

/// Where a scene stands on the screen: its own 0, 0 and its scale.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    pub origin: Pos2,
    pub scale: f32,
}

impl Fit {
    pub fn at(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }

    pub fn back(&self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.scale).to_pos2()
    }

    pub fn area(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.at(r.min), self.at(r.max))
    }
}

pub struct Camera {
    eye: V3,
    axes: [V3; 3],
    zoom: f32,
    middle: Pos2,
}

impl Camera {
    pub fn new(eye: V3, look: V3, zoom: f32, middle: Pos2) -> Camera {
        let ahead = unit(minus(look, eye));
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        Camera { eye, axes: [right, cross(right, ahead), ahead], zoom, middle }
    }

    pub fn at(&self, p: V3) -> Pos2 {
        let q = minus(p, self.eye);
        let far = dot(q, self.axes[2]);
        pos2(self.middle.x + dot(q, self.axes[0]) * self.zoom / far, self.middle.y - dot(q, self.axes[1]) * self.zoom / far)
    }

    /// The camera for a thing standing at `at`, turned by `turn`.
    pub fn turned(&self, at: V3, turn: f32) -> Seen<'_> {
        let (sin, cos) = turn.sin_cos();
        let [x, y, z] = minus(self.eye, at);
        Seen { camera: self, at, sin, cos, eye: [x * cos + z * sin, y, -x * sin + z * cos] }
    }
}

/// A turned thing as the camera sees it, in the thing's own numbers.
pub struct Seen<'a> {
    camera: &'a Camera,
    at: V3,
    sin: f32,
    cos: f32,
    eye: V3,
}

impl Seen<'_> {
    pub fn at(&self, p: V3) -> Pos2 {
        self.camera.at([self.at[0] + p[0] * self.cos - p[2] * self.sin, self.at[1] + p[1], self.at[2] + p[0] * self.sin + p[2] * self.cos])
    }
}

pub type Cell = [i32; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Block {
    pub cell: Cell,
    pub color: Color32,
    /// How full of its colour its sides are.
    pub fill: f32,
    /// How much of its own light its sides give, 0 to 1.
    pub lit: f32,
}

/// Same-size blocks on one grid.
#[derive(Clone, Default)]
pub struct Blocks {
    pub size: f32,
    pub origin: V3,
    cells: HashMap<Cell, Block>,
}

const SIDES: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn plus(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[derive(Clone, Copy)]
enum Edge {
    /// Between two alike blocks in one surface: only the grid's thin line.
    Grid,
    /// In a corner of the shape.
    Inner,
    Outer,
}

#[derive(Clone)]
pub struct Face {
    pub points: [Pos2; 4],
    edges: [Edge; 4],
    pub block: Block,
    pub side: Cell,
    far: f32,
}

impl Face {
    pub fn middle(&self) -> Pos2 {
        (self.points.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2()) / 4.0).to_pos2()
    }

    pub fn has(&self, p: Pos2) -> bool {
        let mut inside = false;
        for i in 0..4 {
            let (a, b) = (self.points[i], self.points[(i + 3) % 4]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }
}

impl Blocks {
    pub fn new(size: f32, origin: V3) -> Blocks {
        Blocks { size, origin, cells: HashMap::new() }
    }

    pub fn put(&mut self, block: Block) {
        self.cells.insert(block.cell, block);
    }

    pub fn take(&mut self, cell: Cell) -> Option<Block> {
        self.cells.remove(&cell)
    }

    pub fn get_mut(&mut self, cell: Cell) -> Option<&mut Block> {
        self.cells.get_mut(&cell)
    }

    pub fn all(&self) -> impl Iterator<Item = &Block> {
        self.cells.values()
    }

    /// The sides that can be seen, the furthest first.
    pub fn faces(&self, seen: &Seen) -> Vec<Face> {
        let mut out = Vec::new();
        let half = self.size / 2.0;
        for block in self.cells.values() {
            for side in SIDES {
                if self.cells.contains_key(&plus(block.cell, side)) {
                    continue;
                }
                let middle: V3 = std::array::from_fn(|i| self.origin[i] + (block.cell[i] as f32 + 0.5) * self.size + side[i] as f32 * half);
                let way = minus(seen.eye, middle);
                if dot(way, side.map(|v| v as f32)) <= 0.0 {
                    continue;
                }
                let flat = side.iter().position(|v| *v != 0).unwrap_or(0);
                let (j, k) = ((flat + 1) % 3, (flat + 2) % 3);
                let points = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| {
                    let mut p = middle;
                    p[j] += a * half;
                    p[k] += b * half;
                    seen.at(p)
                });
                let edges = [(0, -1), (1, 0), (0, 1), (-1, 0)].map(|(a, b)| {
                    let mut step = block.cell;
                    step[j] += a;
                    step[k] += b;
                    match (self.cells.get(&step), self.cells.contains_key(&plus(step, side))) {
                        (_, true) => Edge::Inner,
                        (Some(next), false) if next.color == block.color => Edge::Grid,
                        _ => Edge::Outer,
                    }
                });
                out.push(Face { points, edges, block: *block, side, far: dot(way, way) });
            }
        }
        // Ties by place, or two blocks would swap from one frame to the next.
        out.sort_by(|a, b| b.far.total_cmp(&a.far).then(a.block.cell.cmp(&b.block.cell)).then(a.side.cmp(&b.side)));
        out
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(part(a.r(), b.r()), part(a.g(), b.g()), part(a.b(), b.b()))
}

/// Light laid over what is there, instead of paint.
pub fn light(color: Color32, strength: f32) -> Color32 {
    let c = color.gamma_multiply(strength);
    Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0)
}

/// How a set of blocks is drawn.
#[derive(Clone, Copy)]
pub struct Look {
    /// The width of an outline, in the scene's numbers.
    pub line: f32,
    pub grid: f32,
    pub glow: f32,
    /// See-through sides: how much of them there is.
    pub clear: Option<f32>,
    /// Faded into the night, 0 to 1.
    pub faded: f32,
}

/// Draws into one mesh, on the screen's points.
pub struct Pen {
    pub mesh: Mesh,
    fit: Fit,
    /// One pixel, in points.
    pixel: f32,
}

impl Pen {
    pub fn new(fit: Fit, pixels_per_point: f32) -> Pen {
        Pen { mesh: Mesh::default(), fit, pixel: 1.0 / pixels_per_point }
    }

    /// A strip from `a` to `b`: how far to its side, and the colour there.
    fn strip(&mut self, a: Pos2, b: Pos2, across: &[(f32, Color32)]) {
        let along = (b - a).normalized();
        let side = along.rot90();
        let first = self.mesh.vertices.len() as u32;
        for end in [a, b] {
            for (out, color) in across {
                self.mesh.colored_vertex(end + side * *out, *color);
            }
        }
        let n = across.len() as u32;
        for i in 0..n - 1 {
            let (p, q) = (first + i, first + n + i);
            self.mesh.add_triangle(p, p + 1, q + 1);
            self.mesh.add_triangle(p, q + 1, q);
        }
    }

    /// A smooth line, `width` in the scene's numbers.
    pub fn line(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32) {
        let (a, b) = (self.fit.at(a), self.fit.at(b));
        let wide = width * self.fit.scale;
        // Thinner than a pixel is a fainter pixel.
        let color = color.gamma_multiply((wide / self.pixel).min(1.0));
        let half = wide.max(self.pixel) / 2.0;
        let (inner, outer) = ((half - self.pixel / 2.0).max(0.0), half + self.pixel / 2.0);
        // Round enough at a corner.
        let cap = (b - a).normalized() * half * 0.6;
        self.strip(a - cap, b + cap, &[(-outer, Color32::TRANSPARENT), (-inner, color), (inner, color), (outer, Color32::TRANSPARENT)]);
    }

    fn glow(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32) {
        let (a, b) = (self.fit.at(a), self.fit.at(b));
        let half = width * self.fit.scale / 2.0;
        self.strip(a, b, &[(-half, Color32::TRANSPARENT), (0.0, color), (half, Color32::TRANSPARENT)]);
    }

    /// Any shape that bulges only outward.
    pub fn shape(&mut self, points: &[Pos2], color: Color32) {
        let first = self.mesh.vertices.len() as u32;
        for p in points {
            self.mesh.colored_vertex(self.fit.at(*p), color);
        }
        for i in 1..points.len() as u32 - 1 {
            self.mesh.add_triangle(first, first + i, first + i + 1);
        }
    }

    /// The same, lit from `from`: `near` there, `far` when `reach` away.
    pub fn pool(&mut self, points: &[Pos2], from: Pos2, reach: f32, near: Color32, far: Color32) {
        let first = self.mesh.vertices.len() as u32;
        self.mesh.colored_vertex(self.fit.at(from), near);
        for p in points {
            self.mesh.colored_vertex(self.fit.at(*p), mix(near, far, (p.distance(from) / reach).min(1.0)));
        }
        let n = points.len() as u32;
        for i in 0..n {
            self.mesh.add_triangle(first, first + 1 + i, first + 1 + (i + 1) % n);
        }
    }

    pub fn outline(&mut self, points: &[Pos2], width: f32, color: Color32) {
        for (i, a) in points.iter().enumerate() {
            self.line(*a, points[(i + 1) % points.len()], width, color);
        }
    }

    pub fn rect(&mut self, middle: Pos2, size: Vec2, color: Color32) {
        let r = Rect::from_center_size(middle, size);
        self.shape(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], color);
    }

    /// A round light or shade: `color` at the middle, `part` of it at half way.
    pub fn blob(&mut self, middle: Pos2, size: Vec2, color: Color32, part: f32) {
        const AROUND: u32 = 48;
        let first = self.mesh.vertices.len() as u32;
        self.mesh.colored_vertex(self.fit.at(middle), color);
        for (ring, shade) in [(0.5, color.gamma_multiply(part)), (1.0, Color32::TRANSPARENT)] {
            for i in 0..AROUND {
                let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
                self.mesh.colored_vertex(self.fit.at(middle + Vec2::new(cos * size.x, sin * size.y) * ring), shade);
            }
        }
        for i in 0..AROUND {
            let next = (i + 1) % AROUND;
            let (a, b, c, d) = (first + 1 + i, first + 1 + next, first + 1 + AROUND + i, first + 1 + AROUND + next);
            self.mesh.add_triangle(first, a, b);
            self.mesh.add_triangle(a, c, d);
            self.mesh.add_triangle(a, d, b);
        }
    }

    /// Only the shape of them, in one colour.
    pub fn solid(&mut self, faces: &[Face], color: Color32) {
        for face in faces {
            self.shape(&face.points, color);
        }
    }

    pub fn blocks(&mut self, faces: &[Face], look: Look) {
        for face in faces {
            let color = mix(face.block.color, GROUND, look.faded);
            let side = match face.side {
                [_, 1, _] => 0.2,
                [_, _, 1 | -1] => 0.12,
                _ => 0.07,
            };
            let mut fill = mix(GROUND, color, (face.block.fill * side).min(1.0));
            if face.block.lit > 0.0 {
                fill = mix(fill, color, face.block.lit);
            }
            self.shape(&face.points, look.clear.map_or(fill, |a| fill.gamma_multiply(a)));
            let big = face.points[0].distance(face.points[2]) * self.fit.scale;
            for (i, edge) in face.edges.iter().enumerate() {
                let (a, b) = (face.points[i], face.points[(i + 1) % 4]);
                match edge {
                    Edge::Grid => {
                        let strength = look.grid * (big / 14.0).min(1.0);
                        if strength > 0.02 {
                            self.line(a, b, look.line * 0.55, color.gamma_multiply(strength));
                        }
                    }
                    Edge::Outer if look.glow > 0.0 => {
                        self.glow(a, b, look.line * 6.0, color.gamma_multiply(0.26 * look.glow));
                        self.line(a, b, look.line, color);
                    }
                    _ => self.line(a, b, look.line, color),
                }
            }
        }
    }
}

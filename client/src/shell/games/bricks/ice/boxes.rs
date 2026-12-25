//! One box in neon: dark translucent-looking faces and glowing edges, for the
//! cube's bricks and the loose ones alike.

use eframe::egui::{epaint::Vertex, Color32, Mesh, Painter, Shape, Stroke};
use rapier3d::prelude::{Rotation, Vector};

use super::{camera::Camera, cube::Cube, ink};

/// Where the light comes from.
const LIGHT: Vector = Vector::new(-0.35, 0.85, 0.4);

/// Faces: which way each looks, and its corners in order. A corner's bits are
/// its x, y and z.
const FACES: [([i32; 3], [usize; 4]); 6] = [
    ([1, 0, 0], [1, 3, 7, 5]),
    ([-1, 0, 0], [0, 4, 6, 2]),
    ([0, 1, 0], [2, 6, 7, 3]),
    ([0, -1, 0], [0, 1, 5, 4]),
    ([0, 0, 1], [4, 5, 7, 6]),
    ([0, 0, -1], [0, 2, 3, 1]),
];

/// How an edge is drawn: a seam in one face, between bricks, or the outline.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Edge {
    Seam,
    Joint,
    Rim,
}

pub(super) struct Block<'a> {
    pub turn: Rotation,
    pub at: Vector,
    pub size: Vector,
    pub color: Color32,
    pub flash: f32,
    /// A brick still in the cube: faces against a neighbour aren't drawn, and
    /// only the cube's own outline glows.
    pub cell: Option<(&'a Cube, [i32; 3])>,
}

fn corner(i: usize) -> [i32; 3] {
    [0, 1, 2].map(|axis| if i & (1 << axis) == 0 { -1 } else { 1 })
}

fn edge_of(cube: &Cube, at: [i32; 3], face: [i32; 3], a: usize, b: usize) -> Edge {
    let (a, b) = (corner(a), corner(b));
    let side: [i32; 3] = std::array::from_fn(|i| if face[i] != 0 { 0 } else { (a[i] + b[i]) / 2 });
    let next = cube.cell(std::array::from_fn(|i| at[i] + side[i]));
    let over = cube.cell(std::array::from_fn(|i| at[i] + side[i] + face[i]));
    if over.is_some_and(|c| c.on) {
        Edge::Joint
    } else if next.is_some_and(|c| c.on && c.grow == 1.0) {
        Edge::Seam
    } else {
        Edge::Rim
    }
}

/// Draws the box; `u` is the width one of the drawing's line units takes.
pub(super) fn paint(painter: &Painter, cam: &Camera, block: &Block, u: f32) {
    let corners: [_; 8] = std::array::from_fn(|i| {
        let c = Vector::from_array(corner(i).map(|v| v as f32 * 0.5)) * block.size;
        cam.at(block.turn * c + block.at).at
    });
    let eye = Camera::eye();
    let mut edges: Vec<(Edge, usize, usize)> = Vec::with_capacity(16);
    for (face, idx) in FACES {
        if let Some((cube, at)) = block.cell {
            let beside = cube.cell(std::array::from_fn(|i| at[i] + face[i]));
            if beside.is_some_and(|c| c.on && c.grow == 1.0) {
                continue;
            }
        }
        let out = Vector::from_array(face.map(|v| v as f32));
        let normal = block.turn * out;
        let middle = block.at + block.turn * (out * 0.5 * block.size);
        if normal.dot(eye - middle) <= 0.0 {
            continue;
        }
        let far = (0.11 + 0.3 * normal.dot(LIGHT).max(0.0) + block.flash * 0.32).clamp(0.0, 0.8);
        // Bare triangles: egui's soft edge on a face seen nearly from its side
        // shoots a hairline across the whole ice. The lines cover the edges.
        let mut quad = Mesh::default();
        quad.vertices.extend(idx.map(|i| Vertex::untextured(corners[i], ink::shade(block.color, far))));
        quad.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(Shape::mesh(quad));
        for e in 0..4 {
            let (a, b) = (idx[e], idx[(e + 1) % 4]);
            let kind = block.cell.map_or(Edge::Rim, |(cube, at)| edge_of(cube, at, face, a, b));
            let (a, b) = (a.min(b), a.max(b));
            if !edges.contains(&(kind, a, b)) {
                edges.push((kind, a, b));
            }
        }
    }
    let line = |kind: Edge, alpha: f32, width: f32, color: Color32| {
        let stroke = Stroke::new(width * u, ink::faded(color, alpha));
        for &(_, a, b) in edges.iter().filter(|e| e.0 == kind) {
            painter.line_segment([corners[a], corners[b]], stroke);
        }
    };
    let extra = block.flash * 0.3;
    line(Edge::Seam, 0.3 + extra, 1.1, block.color);
    line(Edge::Joint, 0.55 + extra, 1.6, block.color);
    line(Edge::Rim, 0.1, 15.0, block.color);
    line(Edge::Rim, 0.2, 7.0, block.color);
    let hot = if block.flash > 0.55 { ink::rgb(0x00ff_e9f5) } else { block.color };
    line(Edge::Rim, 1.0, 2.5, hot);
}

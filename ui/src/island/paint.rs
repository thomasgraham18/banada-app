//! The island on the screen, back to front, and what is under the pointer: the
//! same list says both.

use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Shape, Stroke, Vec2};

use super::{
    corner, rgb, things::{self, Bit}, top_of, Aim, Block, Cell, Isle, Kind, Rise, Side, Thing, View, CH, CHIP, FALL, HH, HW, N, S, TOP,
};
use crate::pal;

const SEAM: Color32 = rgb(0x1d_2a5e);
/// The sea around it, lit a little.
const FOAM: Color32 = rgb(0x1e_3660);
/// The rim's glow while the server sleeps.
const ASLEEP: Color32 = rgb(0x6f_7fc0);
/// The glow is rings around the rim, each wider and fainter (how far out, how
/// wide, how strong). One wide line would fold over itself in the notches.
const GLOW: [(f32, f32, f32); 4] = [(8.75, 2.5, 0.28), (11.25, 2.5, 0.18), (13.75, 2.5, 0.11), (16.5, 3.0, 0.05)];

/// Up to four corners.
#[derive(Clone, Copy)]
struct Poly {
    at: [Pos2; 4],
    n: usize,
}

impl Poly {
    fn four(at: [Pos2; 4]) -> Poly {
        Poly { at, n: 4 }
    }

    fn new(points: impl Iterator<Item = Pos2>) -> Poly {
        let mut poly = Poly { at: [Pos2::ZERO; 4], n: 0 };
        for p in points.take(4) {
            poly.at[poly.n] = p;
            poly.n += 1;
        }
        poly
    }

    fn points(&self) -> &[Pos2] {
        &self.at[..self.n]
    }

    fn has(&self, p: Pos2) -> bool {
        let pts = self.points();
        let mut hit = false;
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[j]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                hit = !hit;
            }
            j = i;
        }
        hit
    }
}

/// A cell's top.
fn diamond((x, y, z): Cell) -> Poly {
    let (x, y, z) = (x as f32, y as f32, z as f32);
    Poly::four([corner(x, y, z), corner(x + 1.0, y, z), corner(x + 1.0, y + 1.0, z), corner(x, y + 1.0, z)])
}

/// The top, left and right faces of a block with its top's middle at `c`.
fn box_faces(c: Pos2, size: f32) -> [Poly; 3] {
    let (a, b, deep) = (47.0 * size, 24.0 * size, vec2(0.0, 34.0 * size));
    let [n, e, s, w] = [c + vec2(0.0, -b), c + vec2(a, 0.0), c + vec2(0.0, b), c + vec2(-a, 0.0)];
    [Poly::four([n, e, s, w]), Poly::four([w, s, s + deep, w + deep]), Poly::four([e, s, s + deep, e + deep])]
}

/* ---- doors and roofs: faces of any shape ---- */

type Corners = &'static [[f32; 3]];

/// The top, the left gable and the right one of a roof rising one way.
fn slope(rise: Rise) -> [(Corners, Side); 3] {
    const PX: [Corners; 3] = [&[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]], &[[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]], &[[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]]];
    const NX: [Corners; 3] = [&[[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]], &[[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0]], &[]];
    const PY: [Corners; 3] = [&[[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0]], &[[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]], &[[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 1.0]]];
    const NY: [Corners; 3] = [&[[1.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]], &[], &[[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]];
    let [top, left, right] = match rise {
        Rise::Nx => NX,
        Rise::Py => PY,
        Rise::Ny => NY,
        _ => PX,
    };
    [(top, Side::Top), (left, Side::Left), (right, Side::Right)]
}

/// A door's or a roof's faces in its cell: corners, colour and which side.
fn faces(block: Block) -> Vec<(Vec<[f32; 3]>, Color32, Side)> {
    let wall = colors(Kind::Planks);
    let look = colors(block.kind());
    let face = |corners: &[[f32; 3]], color, side| (corners.to_vec(), color, side);
    match block {
        Block::Roof(Rise::Ry) => vec![
            face(&[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.5, 1.0, 0.5], [0.5, 0.0, 0.5]], look[0], Side::Top),
            face(&[[0.5, 0.0, 0.5], [0.5, 1.0, 0.5], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]], look[2], Side::Top),
            face(&[[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.5, 1.0, 0.5]], wall[1], Side::Left),
        ],
        Block::Roof(Rise::Rx) => vec![
            face(&[[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.5, 0.5], [1.0, 0.5, 0.5]], look[0], Side::Top),
            face(&[[1.0, 0.5, 0.5], [0.0, 0.5, 0.5], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]], look[1], Side::Top),
            face(&[[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.5, 0.5]], wall[2], Side::Right),
        ],
        Block::Roof(rise) => {
            let top = match rise {
                Rise::Nx => look[2],
                Rise::Ny => look[1],
                _ => look[0],
            };
            slope(rise).into_iter().zip([top, wall[1], wall[2]]).filter(|((c, _), _)| !c.is_empty()).map(|((c, side), color)| face(c, color, side)).collect()
        }
        Block::Door { y, open, .. } => {
            let along_x = y != open;
            let [a, b, c, e] = if along_x && open {
                [0.0, 1.0, 0.0, 0.2]
            } else if along_x {
                [0.0, 1.0, 0.8, 1.0]
            } else if open {
                [0.0, 0.2, 0.0, 1.0]
            } else {
                [0.8, 1.0, 0.0, 1.0]
            };
            vec![
                face(&[[a, c, 1.0], [a, e, 1.0], [b, e, 1.0], [b, c, 1.0]], look[0], Side::Top),
                face(&[[a, e, 0.0], [b, e, 0.0], [b, e, 1.0], [a, e, 1.0]], look[1], Side::Left),
                face(&[[b, e, 0.0], [b, c, 0.0], [b, c, 1.0], [b, e, 1.0]], look[2], Side::Right),
            ]
        }
        Block::Land | Block::Plain(_) => Vec::new(),
    }
}

/// Top, left side, right side.
pub(super) fn colors(kind: Kind) -> [Color32; 3] {
    let clear = |r, g, b, a| Color32::from_rgba_unmultiplied(r, g, b, a);
    match kind {
        Kind::Snow => [rgb(0xf3_f8ff), rgb(0xa8_735c), rgb(0x8a_5a4b)],
        Kind::Earth => [rgb(0xb9_8468), rgb(0xa8_735c), rgb(0x8a_5a4b)],
        Kind::Ice => [rgb(0xc9_f6ff), rgb(0x7f_d3ee), rgb(0x5c_b0db)],
        Kind::Stone => [rgb(0xc3_cbe6), rgb(0x8d_97bf), rgb(0x74_7eaa)],
        Kind::Wood => [rgb(0xe8_bd8d), rgb(0xa8_735c), rgb(0x8a_5a4b)],
        Kind::Lamp => [rgb(0xff_f0bf), rgb(0xff_c873), rgb(0xf2_a24f)],
        Kind::Planks => [rgb(0xff_dcae), rgb(0xec_b980), rgb(0xcf_9560)],
        Kind::Glass => [clear(0xe8, 0xfd, 0xff, 0xb0), clear(0xa9, 0xef, 0xff, 0x66), clear(0x7f, 0xd3, 0xee, 0x66)],
        Kind::Door => [rgb(0xe5_8a6d), rgb(0xd9_745c), rgb(0xb9_5a4b)],
        Kind::Roof => [rgb(0xd9_c8ff), rgb(0xab_8ff2), rgb(0x84_68cf)],
    }
}

fn bit_colors(bit: Bit) -> ([Color32; 3], Option<Kind>) {
    let of = |a, b, c| ([rgb(a), rgb(b), rgb(c)], None);
    match bit {
        Bit::Leaf => of(0x5e_daa6, 0x2f_9f7c, 0x24_7c66),
        Bit::Snowy => of(0xf3_f8ff, 0x2f_9f7c, 0x24_7c66),
        Bit::Star => (colors(Kind::Lamp), Some(Kind::Lamp)),
        Bit::Bark => of(0xb9_8468, 0x8f_5e4c, 0x74_4a3f),
        Bit::Pole => of(0xe8_bd8d, 0xb9_8468, 0x8f_5e4c),
        Bit::Mint => of(0xa9_ffe0, 0x5e_f2c2, 0x3c_c79c),
        Bit::Ember => of(0xff_9a5c, 0xff_6f45, 0xe2_502f),
        Bit::Flame => of(0xff_e9a0, 0xff_c24f, 0xff_9a3c),
    }
}

/* ---- drawing with the drawing's points ---- */

fn polygon(painter: &Painter, view: View, points: &[Pos2], fill: Color32) {
    painter.add(Shape::convex_polygon(points.iter().map(|&p| view.pos(p)).collect(), fill, Stroke::NONE));
}

fn closed(painter: &Painter, view: View, points: &[Pos2], wide: f32, color: Color32) {
    painter.add(Shape::closed_line(points.iter().map(|&p| view.pos(p)).collect(), Stroke::new(wide * view.k, color)));
}

fn line(painter: &Painter, view: View, points: &[Pos2], wide: f32, color: Color32) {
    painter.add(Shape::line(points.iter().map(|&p| view.pos(p)).collect(), Stroke::new(wide * view.k, color)));
}

/// Warm light round a point, fading to nothing.
fn halo(painter: &Painter, view: View, at: Pos2, radius: f32, alpha: f32) {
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

/// What a cube is drawn like.
struct Paint {
    colors: [Color32; 3],
    /// The marks of this kind go on it.
    kind: Option<Kind>,
    size: f32,
    width: f32,
    /// Top, left, right: which sides show.
    show: [bool; 3],
    lit: Option<Side>,
}

/// A block with the middle of its top at `c`.
fn cube(painter: &Painter, view: View, c: Pos2, paint: &Paint) {
    let &Paint { colors: [up, left, right], kind, size, width, show: [t, l, r], lit } = paint;
    let p = |x: f32, y: f32| c + vec2(x, y) * size;
    let [top, west, east] = box_faces(c, size);
    let [n, e, s, w] = [p(0.0, -24.0), p(47.0, 0.0), p(0.0, 24.0), p(-47.0, 0.0)];
    let down = vec2(0.0, 34.0 * size);
    if l {
        polygon(painter, view, west.points(), left);
    }
    if r {
        polygon(painter, view, &[e, s, s + down, e + down], right);
    }
    if t {
        polygon(painter, view, top.points(), up);
    }
    let mark = |points: &[(f32, f32)], wide: f32, color: Color32| {
        line(painter, view, &points.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), wide * size, color);
    };
    if size > 0.2 {
        match kind {
            // The snow hangs over the edge in steps: how far down each step's
            // two ends reach under the middle.
            Some(Kind::Snow) => {
                for (on, side, color) in [(l, -1.0, rgb(0xdb_eafe)), (r, 1.0, rgb(0xb9_d4f6))] {
                    if on {
                        let edge = |d: f32| p(side * d, 24.0 - d * 24.0 / 47.0);
                        for (from, to, a, b) in [(0.0, 12.0, 36.0, 30.0), (12.0, 24.0, 36.0, 30.0), (24.0, 36.0, 23.0, 17.0), (36.0, 47.0, 25.0, 8.0)] {
                            polygon(painter, view, &[edge(from), edge(to), p(side * to, b), p(side * from, a)], color);
                        }
                    }
                }
            }
            Some(Kind::Ice) if t => {
                mark(&[(-18.0, 1.0), (-2.0, -7.0)], 3.0, Color32::WHITE);
                mark(&[(2.0, 7.0), (14.0, 1.0)], 3.0, Color32::WHITE);
            }
            Some(Kind::Wood) => {
                if t {
                    mark(&[(0.0, -13.0), (25.0, 0.0), (0.0, 13.0), (-25.0, 0.0), (0.0, -13.0)], 2.6, rgb(0xc0_8b5f));
                }
                let grain = Color32::from_rgba_unmultiplied(0x6f, 0x46, 0x3a, 0x88);
                for (on, x, from, to) in [(l, -32.0, 14.0, 32.0), (l, -16.0, 24.0, 44.0), (r, 14.0, 24.0, 38.0), (r, 31.0, 18.0, 38.0)] {
                    if on {
                        mark(&[(x, from), (x, to)], 3.0, grain);
                    }
                }
            }
            Some(Kind::Planks) => {
                if t {
                    for ends in [[(-23.5, -12.0), (23.5, 12.0)], [(-35.0, -6.0), (12.0, 18.0)], [(-12.0, -18.0), (35.0, 6.0)]] {
                        mark(&ends, 2.6, rgb(0xd9_a26a));
                    }
                }
                for (on, side, color) in [(l, -1.0, rgb(0xa8_693f)), (r, 1.0, rgb(0x8f_5638))] {
                    if on {
                        mark(&[(side * 47.0, 17.0), (0.0, 41.0)], 2.6, color);
                        mark(&[(side * 24.0, 12.0), (side * 24.0, 29.0)], 2.6, color);
                        mark(&[(side * 12.0, 35.0), (side * 12.0, 52.0)], 2.6, color);
                    }
                }
            }
            Some(Kind::Lamp) => {
                for (on, side) in [(l, -1.0), (r, 1.0)] {
                    if on {
                        mark(&[(side * 36.0, 14.0), (side * 11.0, 27.0), (side * 11.0, 46.0), (side * 36.0, 33.0), (side * 36.0, 14.0)], 3.0, rgb(0xff_f4cf));
                    }
                }
            }
            Some(Kind::Glass) => {
                let shine = |a| Color32::from_rgba_unmultiplied(255, 255, 255, a);
                if l {
                    mark(&[(-38.0, 34.0), (-24.0, 18.0)], 3.0, shine(0xcc));
                    mark(&[(-28.0, 46.0), (-10.0, 26.0)], 3.0, shine(0xcc));
                }
                if r {
                    mark(&[(14.0, 38.0), (30.0, 22.0)], 3.0, shine(0x99));
                    mark(&[(24.0, 42.0), (38.0, 24.0)], 3.0, shine(0x99));
                }
            }
            _ => {}
        }
    }
    if let Some(side) = lit {
        let (on, face) = match side {
            Side::Top => (t, top),
            Side::Left => (l, west),
            Side::Right => (r, east),
        };
        if on {
            polygon(painter, view, face.points(), pal::cyan().gamma_multiply(0.72));
        }
    }
    let seam = if kind == Some(Kind::Glass) { rgb(0xe8_fdff) } else { SEAM };
    if t && l && r {
        closed(painter, view, &[w, n, e, e + down, s + down, w + down], width, seam);
        line(painter, view, &[w, s, e], width, seam);
        line(painter, view, &[s, s + down], width, seam);
    } else {
        for (on, face) in [(t, [w, n, e, s]), (l, [w, s, s + down, w + down]), (r, [e, s, s + down, e + down])] {
            if on {
                closed(painter, view, &face, width, seam);
            }
        }
    }
}

fn mix(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    a + (b - a) * t
}

/// A door or a roof. `to` puts a corner of its cell into the drawing.
fn solid(painter: &Painter, view: View, block: Block, to: impl Fn([f32; 3]) -> Pos2, lit: Option<Side>, width: f32) {
    for (corners, color, side) in faces(block) {
        let p: Vec<Pos2> = corners.into_iter().map(&to).collect();
        polygon(painter, view, &p, color);
        let last = p[p.len() - 1];
        // A point on the face: `u` along its first side, `v` across.
        let on = |u: f32, v: f32| mix(mix(p[0], p[1], u), mix(last, p[2], u), v);
        match block {
            Block::Roof(_) if side == Side::Top => {
                for v in [1.0 / 3.0, 2.0 / 3.0] {
                    line(painter, view, &[mix(p[0], last, v), mix(p[1], p[2], v)], width, Color32::from_rgba_unmultiplied(0x1d, 0x2a, 0x5e, 0x55));
                }
            }
            // Only the door's broad side has a window or a handle.
            Block::Door { top, .. } if side != Side::Top && p[1].distance(p[0]) > p[2].distance(p[1]) * 0.9 => {
                if top {
                    let window = [on(0.22, 0.25), on(0.78, 0.25), on(0.78, 0.75), on(0.22, 0.75)];
                    polygon(painter, view, &window, rgb(0xff_e3a0));
                    closed(painter, view, &window, width * 0.8, SEAM);
                    line(painter, view, &[on(0.5, 0.25), on(0.5, 0.75)], width * 0.8, SEAM);
                } else {
                    painter.circle_filled(view.pos(on(0.82, 0.8)), width * 1.3 * view.k, rgb(0xff_e3a0));
                    let panel = [on(0.2, 0.15), on(0.68, 0.15), on(0.68, 0.7), on(0.2, 0.7)];
                    closed(painter, view, &panel, width, Color32::from_rgba_unmultiplied(0x8a, 0x3f, 0x38, 0xaa));
                }
            }
            _ => {}
        }
        if lit == Some(side) {
            polygon(painter, view, &p, pal::cyan().gamma_multiply(0.6));
        }
        closed(painter, view, &p, width, SEAM);
    }
}

/// A block as a small picture for the row, the way it lies on the island: in a
/// square `wide` points across with its middle at `center`.
pub fn icon(painter: &Painter, center: Pos2, wide: f32, kind: Kind) {
    let view = View::new(center, wide / 60.0 * 26.0 / (47.0 * S));
    let to = |[x, y, z]: [f32; 3]| pos2((x - y) * HW, (x + y - 1.0) * HH - z * CH);
    match kind {
        Kind::Roof => solid(painter, view, Block::Roof(Rise::Ny), |c| to(c) + vec2(0.0, 9.0), None, 1.6),
        Kind::Door => {
            for (lift, top) in [(0.0, false), (1.0, true)] {
                let half = Block::Door { y: true, open: false, top };
                solid(painter, view, half, |[x, y, z]| (to([x, y, z + lift]).to_vec2() * 0.85 + vec2(5.0, 10.0)).to_pos2(), None, 1.6);
            }
        }
        _ => cube(painter, view, pos2(0.0, -10.0), &Paint { colors: colors(kind), kind: Some(kind), size: S, width: 1.6, show: [true; 3], lit: None }),
    }
}

/* ---- what is where, back to front ---- */

/// A block that stands, and how far above its place it is.
#[derive(Clone, Copy)]
struct Placed {
    cell: Cell,
    block: Block,
    drop: f32,
}

enum Item {
    Block(Placed),
    Thing(usize),
    /// What would go here, shown faintly.
    Ghost(Cell, Block),
}

/// The unbroken parts of the columns: (x, y, from, to).
type Runs = Vec<(i32, i32, i32, i32)>;

impl Isle {
    /// How far above its place a falling block is (below it: it gives).
    fn fallen(&self, cell: Cell, now: f64) -> f32 {
        let Some(&born) = self.falls.get(&cell) else { return 0.0 };
        let t = (now - born) as f32 * 1000.0;
        if t < 130.0 {
            -40.0 * (1.0 - (t / 130.0).powi(2))
        } else if t < FALL as f32 * 1000.0 {
            3.5 * ((t - 130.0) / 200.0 * std::f32::consts::PI).sin()
        } else {
            0.0
        }
    }

    /// Everything that stands, in the order it is painted: the ground first;
    /// from there up, blocks and whoever stands there hide each other. And the
    /// columns' runs, for the outline (which waits for a block to land).
    fn scene(&self, things: &[Thing], ghost: &[(Cell, Block)], now: f64) -> (Vec<Item>, Runs) {
        let mut items = Vec::with_capacity(400);
        let mut high: Vec<(f32, Item)> = Vec::with_capacity(400);
        let mut runs = Vec::with_capacity(160);
        for d in 0..2 * N - 1 {
            for x in (d - N + 1).max(0)..=d.min(N - 1) {
                let y = d - x;
                let mut from = None;
                for z in 0..=TOP + 1 {
                    let mut there = false;
                    if let Some(block) = self.block((x, y, z)).filter(|_| z <= TOP) {
                        let drop = self.fallen((x, y, z), now);
                        let item = Item::Block(Placed { cell: (x, y, z), block, drop });
                        if z < 2 {
                            items.push(item);
                        } else {
                            high.push(((x + y) as f32 + z as f32 * 0.01, item));
                        }
                        there = drop >= 0.0;
                    }
                    match (there, from) {
                        (true, None) => from = Some(z),
                        (false, Some(start)) => {
                            runs.push((x, y, start, z));
                            from = None;
                        }
                        _ => {}
                    }
                }
            }
        }
        high.extend(things.iter().enumerate().map(|(n, t)| ((t.spot.x + t.spot.y) as f32 + 0.5, Item::Thing(n))));
        high.extend(ghost.iter().map(|&(c, b)| ((c.0 + c.1) as f32 + c.2 as f32 * 0.01 + 0.005, Item::Ghost(c, b))));
        high.sort_by(|a, b| a.0.total_cmp(&b.0));
        items.extend(high.into_iter().map(|i| i.1));
        (items, runs)
    }

    /// Which sides of a whole block show: top, left, right.
    fn sides(&self, (x, y, z): Cell, block: Block) -> [bool; 3] {
        let glass = Block::Plain(Kind::Glass);
        [(x, y, z + 1), (x, y + 1, z), (x + 1, y, z)].map(|next| {
            let beside = self.raw(next);
            !beside.is_some_and(Block::full) && !(block == glass && beside == Some(glass)) || self.falls.contains_key(&next)
        })
    }

    /// What is drawn under `p` (the drawing's points), the front one.
    pub fn target(&self, p: Pos2, things: &[Thing]) -> Option<Aim> {
        let (items, _) = self.scene(things, &[], f64::MAX);
        let aim = |cell, side| Aim { who: None, cell, side, sea: false, put: None, door: false };
        for item in items.iter().rev() {
            match *item {
                Item::Thing(n) => {
                    let spot = things[n].spot;
                    if spot.body(self.stand(spot.x, spot.y)).contains(p) {
                        return Some(Aim { who: Some(n), ..aim((spot.x as i32, spot.y as i32, -1), Side::Top) });
                    }
                }
                Item::Ghost(..) => {}
                Item::Block(Placed { cell: cell @ (x, y, z), block, .. }) => {
                    let side = if matches!(block, Block::Door { .. } | Block::Roof(_)) {
                        let to = |[a, b, c]: [f32; 3]| corner(x as f32 + a, y as f32 + b, z as f32 + c);
                        faces(block).into_iter().rev().find(|f| Poly::new(f.0.iter().map(|&c| to(c))).has(p)).map(|f| f.2)
                    } else {
                        let c = top_of(cell);
                        // No block's sides are anywhere else.
                        if (p.x - c.x).abs() > HW || p.y < c.y - HH || p.y > c.y + HH + CH {
                            continue;
                        }
                        let show = self.sides(cell, block);
                        let faces = box_faces(c, S);
                        [(Side::Right, 2), (Side::Left, 1), (Side::Top, 0)].into_iter().find(|&(_, i)| show[i] && faces[i].has(p)).map(|f| f.0)
                    };
                    if let Some(side) = side {
                        return Some(self.facing(cell, block, side));
                    }
                }
            }
        }
        // The sea, under everything: the front of it is out of reach.
        for d in (0..21).rev() {
            for x in (0..N).rev() {
                let y = d - x;
                if (0..N).contains(&y) && diamond((x, y, 0)).has(p) {
                    return Some(Aim { sea: true, put: Some((x, y, 0)), ..aim((x, y, -1), Side::Top) });
                }
            }
        }
        None
    }

    /// The aim at one side of a block: where the next one would go.
    fn facing(&self, cell @ (x, y, z): Cell, block: Block, side: Side) -> Aim {
        let mut put = match side {
            Side::Top => (x, y, z + 1),
            Side::Left => (x, y + 1, z),
            Side::Right => (x + 1, y, z),
        };
        // A roof goes on up the way it rises.
        if let (Block::Roof(rise), Side::Top, Kind::Roof) = (block, side, self.hand()) {
            let up = match rise {
                Rise::Px => Some((x + 1, y, z + 1)),
                Rise::Nx => Some((x - 1, y, z + 1)),
                Rise::Py => Some((x, y + 1, z + 1)),
                Rise::Ny => Some((x, y - 1, z + 1)),
                Rise::Rx | Rise::Ry => None,
            };
            if let Some(up) = up.filter(|&u| super::in_grid(u.0, u.1) && self.raw(u).is_none()) {
                put = up;
            }
        }
        Aim { who: None, cell, side, sea: false, put: super::in_grid(put.0, put.1).then_some(put), door: matches!(block, Block::Door { .. }) }
    }

    /// The island and what stands on it. `awake`: its rim glows mint; else a
    /// dull blue. `pointer`: what it is on lights up, and where a block would
    /// go shows. `highs`: how high each of `things` is (`settle`). Whatever has
    /// no model is drawn by `thing`: its number, the middle of its feet and how
    /// far into a shake it is.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, painter: &Painter, view: View, now: f64, moves: bool, awake: bool, pointer: Option<Pos2>, things: &[Thing], highs: &[f32], mut thing: impl FnMut(usize, Pos2, Option<f32>)) {
        let aim = pointer.and_then(|p| self.target(p, things));
        let ghost = aim.filter(|a| a.who.is_none() && !a.door).and_then(|a| a.put).map_or_else(Vec::new, |put| self.plan(put, things));
        let (items, runs) = self.scene(things, &ghost, now);
        self.outline(painter, view, &runs, awake);
        for item in items {
            match item {
                Item::Block(Placed { cell: cell @ (x, y, z), block, drop }) => {
                    // A door is one thing: both its halves light up.
                    let other = match block {
                        Block::Door { top, .. } => (x, y, if top { z - 1 } else { z + 1 }),
                        _ => cell,
                    };
                    let lit = aim.and_then(|a| (a.dig() == Some(cell) || a.dig() == Some(other)).then_some(a.side));
                    if matches!(block, Block::Door { .. } | Block::Roof(_)) {
                        solid(painter, view, block, |[a, b, c]| corner(x as f32 + a, y as f32 + b, z as f32 + c) + vec2(0.0, drop), lit, 1.6);
                        continue;
                    }
                    let show = self.sides(cell, block);
                    if show == [false; 3] {
                        continue;
                    }
                    let c = top_of(cell) + vec2(0.0, drop);
                    let kind = block.kind();
                    cube(painter, view, c, &Paint { colors: colors(kind), kind: Some(kind), size: S, width: 1.6, show, lit });
                    if kind == Kind::Lamp {
                        halo(painter, view, c + vec2(0.0, 8.0), 105.0, 0.26);
                    }
                }
                Item::Thing(n) => self.standing(painter, view, now, moves, n, &things[n], highs[n], &mut thing),
                Item::Ghost(cell @ (x, y, z), block) => {
                    let mut faint = painter.clone();
                    faint.multiply_opacity(0.5);
                    if matches!(block, Block::Door { .. } | Block::Roof(_)) {
                        solid(&faint, view, block, |[a, b, c]| corner(x as f32 + a, y as f32 + b, z as f32 + c), None, 1.6);
                    } else if self.used {
                        let kind = block.kind();
                        cube(&faint, view, top_of(cell), &Paint { colors: colors(kind), kind: Some(kind), size: S, width: 1.6, show: [true; 3], lit: None });
                    }
                }
            }
        }
        for &(c, born) in self.rings.iter().filter(|r| r.1 <= now) {
            let t = ((now - born) / CHIP).clamp(0.0, 1.0) as f32;
            let radius = vec2(10.0 + 34.0 * t, 5.0 + 17.0 * t) * view.k;
            painter.add(Shape::ellipse_stroke(view.pos(c), radius, Stroke::new(2.4 * view.k, pal::cyan().gamma_multiply(1.0 - t))));
        }
        for chip in self.chips.iter().filter(|c| c.born <= now) {
            let t = ((now - chip.born) / CHIP).clamp(0.0, 1.0) as f32;
            let c = view.pos(chip.at + chip.by * t + vec2(0.0, 70.0 * t * t));
            let turn = eframe::egui::emath::Rot2::from_angle(3.5 * t);
            let half = 4.0 * view.k;
            let corners = [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)];
            let alpha = 1.0 - t * t;
            painter.add(Shape::convex_polygon(corners.map(|v| c + turn * v).to_vec(), chip.color.gamma_multiply(alpha), Stroke::new(1.6 * view.k, SEAM.gamma_multiply(alpha))));
        }
    }

    /// Someone or something that stands there, with its shadow.
    #[allow(clippy::too_many_arguments)]
    fn standing(&self, painter: &Painter, view: View, now: f64, moves: bool, n: usize, thing: &Thing, high: f32, art: &mut impl FnMut(usize, Pos2, Option<f32>)) {
        let spot = thing.spot;
        let c = super::at(spot.x, spot.y, high);
        let shaken = self.shaken(&thing.who, now).filter(|_| moves);
        let wide = if thing.model.is_some() { spot.w * 0.8 } else { spot.w };
        let shadow = Color32::from_rgba_unmultiplied(0x24, 0x35, 0x6f, 82);
        painter.add(Shape::ellipse_filled(view.pos(c + vec2(0.0, 3.0)), vec2(wide * 0.36, wide * 0.11) * view.k, shadow));
        let Some(model) = thing.model else {
            // Art hops when shaken.
            let hop = shaken.map_or(0.0, |t| {
                let up = -34.0 * ((t / 0.6).min(1.0) * std::f32::consts::PI).sin().max(0.0);
                up - if t > 0.6 { 10.0 * ((t - 0.6) / 0.4 * std::f32::consts::PI).sin() } else { 0.0 }
            });
            art(n, c + vec2(0.0, spot.dy * 0.7 + hop), shaken);
            return;
        };
        // What is made of blocks bends.
        let bent = view.leaning(shaken.map_or(0.0, |t| (t * 22.0).sin() * 0.07 * (1.0 - t)), c.y);
        let fire = model == things::Model::Fire;
        // Shaken, the fire burns faster.
        let time = moves.then_some(now + 0.9 * f64::from(shaken.unwrap_or(0.0)));
        let (foot, glow) = if fire { (c + vec2(0.0, 4.0), rgb(0xff_b36b)) } else { (c + vec2(0.0, 3.0), pal::mint()) };
        things::built(model, time, |blocks| voxels(painter, bent, blocks, foot, glow));
        if fire {
            halo(painter, view, c - vec2(0.0, 10.0), if shaken.is_some() { 110.0 } else { 80.0 }, 0.3);
        }
    }

    /// The sea round the island, its dark rim and the glow. Every shape is
    /// stroked for the solid rim; the faint parts go round all of them at once.
    fn outline(&self, painter: &Painter, view: View, runs: &Runs, awake: bool) {
        // What is outlined: whole blocks as columns, a door or roof by its own
        // shape.
        let mut columns: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(runs.len());
        let mut odd: Vec<(Cell, Block)> = Vec::new();
        for &(x, y, a, b) in runs {
            let mut from = a;
            for z in a..=b {
                let shaped = (z < b).then(|| self.raw((x, y, z))).flatten().filter(|k| matches!(k, Block::Door { .. } | Block::Roof(_)));
                if (z == b || shaped.is_some()) && z > from {
                    columns.push((x, y, from, z));
                }
                if let Some(block) = shaped {
                    odd.push(((x, y, z), block));
                    from = z + 1;
                }
            }
        }
        let ground: Vec<(i32, i32)> = runs.iter().filter(|r| r.2 == 0).map(|r| (r.0, r.1)).collect();
        let lines = Lines::of(painter.ctx(), (columns, odd, ground));
        for round in &lines.foam {
            closed(painter, view, round, 5.0, Color32::from_rgba_unmultiplied(0x7f, 0xf0, 0xff, 0x33));
        }
        for shape in &lines.sea {
            polygon(painter, view, shape, FOAM);
        }
        let glow = if awake { pal::mint() } else { ASLEEP };
        if awake {
            let strength = crate::look().glow;
            for ((_, wide, alpha), ring) in GLOW.iter().zip(&lines.glow).rev() {
                for round in ring {
                    closed(painter, view, round, *wide, glow.gamma_multiply(alpha * strength));
                }
            }
        }
        for shape in &lines.shapes {
            closed(painter, view, shape, 15.0, glow);
        }
        for shape in &lines.shapes {
            closed(painter, view, shape, 8.0, SEAM);
        }
        for shape in &lines.shapes {
            polygon(painter, view, shape, SEAM);
        }
    }
}

fn voxels(painter: &Painter, view: View, blocks: &things::Voxels, foot: Pos2, glow: Color32) {
    let m = blocks.scale;
    let deep = CH * m * 1.12;
    let at: Vec<Pos2> = blocks.cubes.iter().map(|c| foot + vec2((c.x - c.y) as f32 * HW * m, (c.x + c.y) as f32 * HH * m - (c.z + 1) as f32 * deep)).collect();
    for (wide, color) in [(10.0, glow), (5.0, SEAM)] {
        for &c in &at {
            closed(painter, view, &hexagon(c, HW * m, HH * m, deep), wide, color);
        }
    }
    for (&c, voxel) in at.iter().zip(&blocks.cubes) {
        let (colors, kind) = bit_colors(voxel.bit);
        cube(painter, view, c, &Paint { colors, kind, size: S * m, width: 1.1, show: [voxel.top, voxel.left, voxel.right], lit: None });
    }
}

/// A column's outline: its top diamond drawn down by `deep`.
fn hexagon(c: Pos2, a: f32, b: f32, deep: f32) -> [Pos2; 6] {
    [c + vec2(0.0, -b), c + vec2(a, 0.0), c + vec2(a, deep), c + vec2(0.0, b + deep), c + vec2(-a, deep), c + vec2(-a, 0.0)]
}

/* ---- the outline round many shapes ---- */

/// Columns, doors and roofs, and the columns that stand in the sea.
type Key = (Vec<(i32, i32, i32, i32)>, Vec<(Cell, Block)>, Vec<(i32, i32)>);

/// The island's outlines, worked out again only when a block comes or goes.
struct Lines {
    shapes: Vec<Vec<Pos2>>,
    sea: Vec<Vec<Pos2>>,
    foam: Vec<Vec<Pos2>>,
    glow: Vec<Vec<Vec<Pos2>>>,
}

impl Lines {
    fn of(ctx: &egui::Context, key: Key) -> Arc<Lines> {
        let id = egui::Id::unique("island-lines");
        if let Some((_, lines)) = ctx.data(|d| d.get_temp::<(Arc<Key>, Arc<Lines>)>(id)).filter(|kept| *kept.0 == key) {
            return lines;
        }
        let (columns, odd, ground) = &key;
        let mut shapes: Vec<Vec<Pos2>> = columns.iter().map(|&(x, y, from, to)| hexagon(top_of((x, y, to - 1)), HW, HH, (to - from) as f32 * CH).to_vec()).collect();
        for &((x, y, z), block) in odd {
            for (corners, ..) in faces(block) {
                let mut shape: Vec<Pos2> = corners.into_iter().map(|[a, b, c]| corner(x as f32 + a, y as f32 + b, z as f32 + c)).collect();
                // Clockwise on the screen, as `union` wants them.
                let area: f32 = edges(&shape).map(|(a, b)| cross(a.to_vec2(), b.to_vec2())).sum();
                if area.abs() < 1.0 {
                    continue;
                }
                if area < 0.0 {
                    shape.reverse();
                }
                shapes.push(shape);
            }
        }
        let sea: Vec<Vec<Pos2>> = ground
            .iter()
            .map(|&(x, y)| {
                let c = top_of((x, y, -1));
                vec![c + vec2(0.0, -HH - 9.0), c + vec2(HW + 17.0, 0.0), c + vec2(0.0, HH + 9.0), c + vec2(-HW - 17.0, 0.0)]
            })
            .collect();
        let glow = GLOW.iter().map(|g| union(&shapes.iter().map(|s| grown(s, g.0)).collect::<Vec<_>>())).collect();
        let lines = Arc::new(Lines { foam: union(&sea), shapes, sea, glow });
        ctx.data_mut(|d| d.insert_temp(id, (Arc::new(key), lines.clone())));
        lines
    }
}

/// A convex shape, clockwise on the screen, with each side `by` further out. A
/// sharp corner doesn't shoot off.
fn grown(shape: &[Pos2], by: f32) -> Vec<Pos2> {
    let n = shape.len();
    let out = |a: Pos2, b: Pos2| vec2(b.y - a.y, a.x - b.x).normalized();
    (0..n)
        .map(|i| {
            let (a, b) = (out(shape[(i + n - 1) % n], shape[i]), out(shape[i], shape[(i + 1) % n]));
            let miter = (a + b) * (by / (1.0 + a.dot(b)).max(0.3));
            shape[i] + miter
        })
        .collect()
}

fn edges(shape: &[Pos2]) -> impl Iterator<Item = (Pos2, Pos2)> + '_ {
    (0..shape.len()).map(|i| (shape[i], shape[(i + 1) % shape.len()]))
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// The outline of convex shapes taken together: closed loops.
pub(super) fn union(shapes: &[Vec<Pos2>]) -> Vec<Vec<Pos2>> {
    let bounds: Vec<egui::Rect> = shapes.iter().map(|s| egui::Rect::from_points(s).expand(0.5)).collect();
    let mut parts: Vec<(Pos2, Pos2)> = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        for (a, b) in edges(shape) {
            // Looked at a hair outside, so that a side two shapes share is in.
            let out = vec2(b.y - a.y, a.x - b.x).normalized() * 0.05;
            let reach = egui::Rect::from_two_pos(a, b);
            let mut free = vec![(0.0_f32, 1.0_f32)];
            for (j, other) in shapes.iter().enumerate().filter(|(j, _)| *j != i && bounds[*j].intersects(reach)) {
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
            let Some(next) = (0..parts.len()).min_by(|&i, &j| parts[i].0.distance_sq(end).total_cmp(&parts[j].0.distance_sq(end))) else { break };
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

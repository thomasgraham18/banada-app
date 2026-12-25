//! What stands on the credits page in neon blocks: the four people's cubes and
//! the small ones beside what is borrowed. Each is worked out once and kept.

use std::sync::Arc;

use eframe::egui::{self, epaint::Mesh, vec2, Color32, Id, Painter, Pos2, Rect, Shape, Vec2};

use super::super::simple::vox::{mix, Block, Blocks, Camera, Face, Fit, Look, Pen, GROUND, AMBER, CORAL, CYAN, GOLD, ICE, MINT, PINK, VIOLET, WOOD, V3};

/// Points as they are, for the pen.
pub const PLAIN: Fit = Fit { origin: Pos2::ZERO, scale: 1.0 };

/// Kept until its `stamp` (what it depends on) changes: a drawing around 0, 0.
pub fn kept(ctx: &egui::Context, id: Id, stamp: Vec<u32>, make: impl FnOnce() -> Mesh) -> Arc<Mesh> {
    type Kept = (Vec<u32>, Arc<Mesh>);
    if let Some((of, mesh)) = ctx.data(|d| d.get_temp::<Kept>(id)) {
        if of == stamp {
            return mesh;
        }
    }
    let mesh = Arc::new(make());
    ctx.data_mut(|d| d.insert_temp(id, (stamp, mesh.clone())));
    mesh
}

pub fn put(painter: &Painter, mesh: &Mesh, at: Pos2) {
    let mut mesh = mesh.clone();
    mesh.translate(at.to_vec2());
    painter.add(Shape::mesh(mesh));
}

/// A camera `far` away from `look`, turned and lifted by angles.
#[derive(Clone, Copy)]
pub struct View {
    pub turn: f32,
    pub up: f32,
    pub far: f32,
    pub look: V3,
}

impl View {
    fn camera(self, zoom: f32, middle: Pos2) -> Camera {
        let up = self.up.to_radians();
        let [x, y, z] = self.look;
        let eye = [self.turn.sin() * self.far * up.cos() + x, self.far * up.sin() + y, self.turn.cos() * self.far * up.cos() + z];
        Camera::new(eye, self.look, zoom, middle)
    }

    /// Filling `room` with `points`: centred across, standing on its bottom.
    pub fn fit(self, points: &[V3], room: Rect) -> Camera {
        let trial = self.camera(1000.0, Pos2::ZERO);
        let seen = points.iter().fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_max(trial.at(*p), trial.at(*p))));
        let k = (room.width() / seen.width()).min(room.height() / seen.height());
        self.camera(1000.0 * k, egui::pos2(room.center().x - seen.center().x * k, room.bottom() - seen.bottom() * k))
    }
}

/// The corners of a box, for `View::fit`.
pub fn corners(from: V3, to: V3) -> Vec<V3> {
    (0..8).map(|i| std::array::from_fn(|a| if i >> a & 1 == 0 { from[a] } else { to[a] })).collect()
}

/// The dark line around each lit block, so that a sign still reads as blocks.
pub fn seams(pen: &mut Pen, faces: &[Face], color: Color32, grid: f32) {
    let line = mix(GROUND, color, 0.18 + 0.5 * grid);
    for face in faces.iter().filter(|f| f.block.lit > 0.5) {
        // Fainter where the blocks are small, or it would eat them.
        let strength = 0.5 * (face.points[0].distance(face.points[1]) / 10.0).clamp(0.5, 1.0);
        for i in 0..4 {
            pen.line(face.points[i], face.points[(i + 1) % 4], 0.8, line.gamma_multiply(strength));
        }
    }
}

/// What is on a cube's front, or what it is made of.
#[derive(Clone, Copy)]
pub enum Front {
    Lit(Color32, &'static [&'static str; 5]),
    /// Grass over earth.
    Grass,
}

/// "Getting the good stuff takes one click", a terminal window, a plan, and the Minecraft side.
pub const THOMAS: Front = Front::Lit(CYAN, &["...#...", "...#...", ".#.#.#.", "..###..", "...#..."]);
pub const JOSH: Front = Front::Lit(AMBER, &["#......", ".#.....", "..#....", ".#.....", "#...###"]);
pub const ROWAN: Front = Front::Lit(VIOLET, &["#.#####", ".......", "#.#####", ".......", "#.###.."]);
pub const SILAS: Front = Front::Grass;

pub const LETTER: Front = Front::Lit(ICE, &[".###.", "#...#", "#####", "#...#", "#...#"]);
pub const GEAR: Front = Front::Lit(CORAL, &[".###.", "##.##", "#...#", "##.##", ".###."]);
pub const PRISM: Front = Front::Lit(MINT, &["..#..", "..#..", ".#.#.", ".#.#.", "#####"]);
pub const SPANNER: Front = Front::Lit(CYAN, &[".#.#.", ".#.#.", ".###.", "..#..", "..#.."]);
pub const SCREEN: Front = Front::Lit(VIOLET, &["#####", "#...#", "#####", "..#..", ".###."]);
pub const SUN: Front = Front::Lit(GOLD, &["#.#.#", ".###.", "#####", ".###.", "#.#.#"]);
pub const NOTE: Front = Front::Lit(PINK, &["..###", "..#.#", "..#..", "###..", "###.."]);

/// A hollow cube of `wide` x `high` x `deep` blocks with `front` on it.
fn cube([wide, high, deep]: [i32; 3], front: Front, fill: f32, lit: f32) -> Blocks {
    let mut out = Blocks::new(1.0, [-wide as f32 / 2.0, 0.0, -deep as f32 / 2.0]);
    let inside = |v: i32, most: i32| v > 0 && v < most - 1;
    for (x, y, z) in (0..wide).flat_map(|x| (0..high).flat_map(move |y| (0..deep).map(move |z| (x, y, z)))) {
        if inside(x, wide) && inside(y, high) && inside(z, deep) {
            continue;
        }
        let (color, fill) = match front {
            Front::Lit(color, _) => (color, fill),
            Front::Grass => {
                let drip = [true, false, true, true, false, true, false, false, true][((x + z) % 9) as usize];
                if y >= high - 2 || y == high - 3 && drip { (MINT, 2.0) } else { (WOOD, 1.5) }
            }
        };
        out.put(Block { cell: [x, y, z], color, fill, lit: 0.0 });
    }
    if let Front::Lit(_, rows) = front {
        for (down, row) in (0..).zip(rows.iter()) {
            for (across, _) in (0..).zip(row.bytes()).filter(|(_, on)| *on == b'#') {
                if let Some(block) = out.get_mut([1 + across, high - 2 - down, deep - 1]) {
                    block.lit = lit;
                }
            }
        }
    }
    out
}

const BIG: [i32; 3] = [9, 7, 8];

/// A person's cube standing at the bottom of a room of `size`, seen from
/// `turn`. Also where feet go on it.
pub fn stand(ctx: &egui::Context, id: Id, front: Front, turn: f32, size: Vec2, u: f32) -> (Arc<Mesh>, Vec2) {
    let half = BIG.map(|v| v as f32 / 2.0);
    let points = corners([-half[0], 0.0, -half[2]], [half[0], BIG[1] as f32, half[2]]);
    let side = 132.0 * u;
    let room = Rect::from_min_max(egui::pos2((size.x - side) / 2.0 + 4.0, 0.0), egui::pos2((size.x + side) / 2.0 - 4.0, size.y - 6.0 * u));
    let camera = View { turn, up: 17.0, far: 44.0, look: [0.0, 3.0, 0.0] }.fit(&points, room);
    let ppp = ctx.pixels_per_point();
    let mesh = kept(ctx, id, [size.x, size.y, u, ppp, turn].map(f32::to_bits).to_vec(), || {
        let mut pen = Pen::new(PLAIN, ppp);
        let look = Look { line: (1.7 * u).max(1.3), grid: 0.26, glow: 1.2, clear: None, faded: 0.0 };
        let faces = cube(BIG, front, 1.5, 0.92).faces(&camera.turned([0.0; 3], 0.0));
        pen.blocks(&faces, look);
        if let Front::Lit(color, _) = front {
            seams(&mut pen, &faces, color, look.grid);
        }
        // The shade under whoever stands on it.
        let feet = camera.at([0.0, BIG[1] as f32, 0.6]);
        pen.blob(feet, vec2(44.0, 10.5) * u, Color32::from_black_alpha(190), 0.5);
        pen.mesh
    });
    (mesh, camera.at([0.0, BIG[1] as f32, 0.6]).to_vec2())
}

/// A small cube filling `rect`.
pub fn small(painter: &Painter, id: Id, rect: Rect, front: Front) {
    let ppp = painter.ctx().pixels_per_point();
    let side = rect.width();
    let mesh = kept(painter.ctx(), id, [side, ppp].map(f32::to_bits).to_vec(), || {
        let camera = View { turn: 0.45, up: 24.0, far: 26.0, look: [0.0, 3.5, 0.0] }
            .fit(&corners([-3.5, 0.0, -3.0], [3.5, 7.0, 3.0]), Rect::from_min_size(Pos2::ZERO, Vec2::splat(side)).shrink(side / 12.0));
        let mut pen = Pen::new(PLAIN, ppp);
        let look = Look { line: (side / 40.0).max(1.2), grid: 0.12, glow: 1.0, clear: None, faded: 0.0 };
        let faces = cube([7, 7, 6], front, 1.7, 0.95).faces(&camera.turned([0.0; 3], 0.0));
        pen.blocks(&faces, look);
        if let Front::Lit(color, _) = front {
            seams(&mut pen, &faces, color, look.grid);
        }
        pen.mesh
    });
    put(painter, &mesh, rect.min);
}

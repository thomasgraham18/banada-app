//! Mr. Walrus's table, as Thomas approved it on December 25 ("His table"): he
//! sits behind the real table, its cloth and its cards, every game lies on it
//! on a ring of its own, and the room takes the colour of the one picked. Far
//! things are painted first, so no card flickers and nothing goes through.

use std::sync::{Arc, Mutex};

use banada_core::{blackjack::Card, gamenight_result::NightGame};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    decks::{self, Look},
    felt, igloo_art, mono_bold, pal, sprite,
};
use eframe::egui::{
    self, epaint::ClippedShape, epaint::Primitive, layers::ShapeIdx, pos2, vec2, Align2, Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions,
};

use super::{
    camera::{Camera, P},
    games::Choice,
};
use crate::shell::{
    buddy,
    games::{full_table::cards, Page},
};

/// The table: how wide, how deep, how high its cloth is, and how thick.
const WIDE: f32 = 9.4;
const DEEP: f32 = 4.9;
const HIGH: f32 = 1.15;
const THICK: f32 = 0.3;
/// The rim round the cloth.
const RIM: f32 = 0.34;
/// The far edge of the table, and where he sits behind it: clear of it in
/// every move he makes here.
const WALRUS: P = [0.0, -0.1, -4.55];
/// Where the games stand, by how many there are.
const FOUR: [[f32; 2]; 4] = [[-2.35, 0.45], [-1.05, 1.3], [1.05, 1.3], [2.35, 0.45]];
/// A card lying on the cloth.
const CARD: f32 = 0.6;
/// How long a laid thing falls, and how long the room takes to turn colour.
const FALL: f64 = 0.34;
const TURN: f32 = 3.2;

/// A game on the table.
#[derive(Clone, Copy)]
pub struct Game {
    pub choice: Choice,
    pub color: Color32,
    /// Not opened yet.
    pub open: bool,
}

pub struct Stage<'a> {
    pub games: &'a [Game],
    /// The one picked.
    pub chosen: usize,
    pub dressed: Dressed,
    pub cards: Look,
    /// Seconds since the picked game was laid down.
    pub since: f64,
    pub moves: bool,
    /// A low window: the games' blocks are drawn larger on their rings.
    pub small: bool,
}

/// What must stay in view.
fn keep() -> Vec<P> {
    let mut keep = vec![[-7.2, 2.6, -1.4], [-7.3, 1.0, -1.1], [-8.4, 1.0, -7.4], [8.4, 1.0, -7.4], [0.0, 4.9, -4.55], [0.0, 4.9, -3.95], [-3.6, 0.5, 2.85], [3.6, 0.5, 2.85]];
    for x in [-4.75, 4.75] {
        for y in [0.3, 1.2] {
            keep.extend([[x, y, -2.4], [x, y, 2.5]]);
        }
    }
    keep
}

/// Where the games' rings are, by how many there are.
pub fn places(games: usize) -> Vec<[f32; 2]> {
    match games {
        4 => FOUR.to_vec(),
        3 => vec![[-2.2, 0.7], [0.0, 1.35], [2.2, 0.7]],
        2 => vec![[-1.4, 1.0], [1.4, 1.0]],
        1 => vec![[0.0, 1.2]],
        // Many (every game open): two rows, and nothing else laid out.
        n => {
            let back = n / 2;
            let row = |k: usize, z: f32| (0..k).map(move |i| [if k > 1 { -3.3 + 6.6 * i as f32 / (k - 1) as f32 } else { 0.0 }, z]);
            row(back, -0.7).chain(row(n - back, 1.15)).collect()
        }
    }
}

/// The most games the table lays cards out for, and names one by one under it.
pub const FEW: usize = 4;

/// Where the name of game `i` of `games` (no more than `FEW`) goes: under the
/// front of the table.
pub fn name_place(camera: &Camera, i: usize, games: usize) -> Pos2 {
    let x = match games {
        4 => [-3.6, -1.3, 1.3, 3.6][i.min(3)],
        1 => 0.0,
        n => -3.6 + 7.2 * i as f32 / (n - 1) as f32,
    };
    camera.point([x, HIGH - 0.4, 2.75])
}

/// The foot of the table's front, under which the names go.
pub fn table_foot(camera: &Camera) -> f32 {
    camera.point([0.0, HIGH - THICK, DEEP / 2.0]).y
}

/// The eye for this room of the window, `under` points of which are words and buttons.
pub fn camera(area: Rect, under: f32) -> Camera {
    Camera::fit(area, under, &keep())
}

fn ground() -> Color32 {
    kit::look().ground
}

/// The night's blue the tables are made of.
fn blue() -> Color32 {
    pal::violet().lerp_to_gamma(pal::run(), 0.6)
}

/// How the room looks for one game, the approved drawing's numbers: the wall
/// of the room from the middle outwards, the cloth from its lamp to its edge,
/// and what the ice blocks' own colour is times.
#[derive(Clone, Copy)]
struct Mood {
    room: [Color32; 3],
    cloth: [Color32; 2],
    wall: [f32; 3],
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Igloo 21 (blue-green), the pot (red), Hold'em (violet), Plinko (amber).
const MOODS: [Mood; 4] = [
    Mood { room: [rgb(0x1b6a72), rgb(0x0d2f4c), rgb(0x06141f)], cloth: [rgb(0x1b3274), rgb(0x0b1644)], wall: [0.7, 1.3, 1.15] },
    Mood { room: [rgb(0x7a2f55), rgb(0x3a1434), rgb(0x14081c)], cloth: [rgb(0x33245f), rgb(0x130f3c)], wall: [1.7, 0.75, 0.85] },
    Mood { room: [rgb(0x4a3aa0), rgb(0x201558), rgb(0x0b0828)], cloth: [rgb(0x2b2472), rgb(0x100d3e)], wall: [1.2, 0.85, 1.45] },
    Mood { room: [rgb(0x8a5420), rgb(0x3c2234), rgb(0x150c18)], cloth: [rgb(0x12406e), rgb(0x081a42)], wall: [1.7, 1.15, 0.65] },
];

/// The mood for the game picked: it turns softly from one to the next.
fn mood(ctx: &Context, kind: Kind, moves: bool) -> Mood {
    let at = match kind {
        Kind::Pot => 1,
        Kind::Holdem => 2,
        Kind::Plinko => 3,
        _ => 0,
    };
    let id = Id::unique("room-mood");
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    let shares: [f32; 4] = ctx.data_mut(|d| {
        let want: [f32; 4] = std::array::from_fn(|i| if i == at { 1.0 } else { 0.0 });
        let kept = d.get_temp_mut_or(id, want);
        let k = if moves { (dt * TURN).min(1.0) } else { 1.0 };
        kept.iter_mut().zip(want).for_each(|(v, w)| *v += (w - *v) * k);
        *kept
    });
    if shares[at] < 0.98 {
        kit::smooth::next(ctx);
    }
    let blend = |of: &dyn Fn(&Mood) -> Color32| {
        let part = |c: usize| MOODS.iter().zip(shares).map(|(m, share)| f32::from(of(m).to_array()[c]) * share).sum::<f32>().round().clamp(0.0, 255.0) as u8;
        Color32::from_rgb(part(0), part(1), part(2))
    };
    Mood {
        room: std::array::from_fn(|i| blend(&|m| m.room[i])),
        cloth: std::array::from_fn(|i| blend(&|m| m.cloth[i])),
        wall: std::array::from_fn(|i| MOODS.iter().zip(shares).map(|(m, share)| m.wall[i] * share).sum()),
    }
}

/// Light that adds to what is under it.
fn light(color: Color32, much: f32) -> Color32 {
    let k = much * kit::look().glow;
    let part = |v: u8| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(part(color.r()), part(color.g()), part(color.b()), 0)
}

// ---------------------------------------------------------------- Shapes ---

fn points(camera: &Camera, of: &[P]) -> Vec<Pos2> {
    of.iter().map(|&p| camera.point(p)).collect()
}

fn fill(painter: &Painter, camera: &Camera, of: &[P], color: Color32) {
    painter.add(Shape::convex_polygon(points(camera, of), color, Stroke::NONE));
}

/// A four-cornered face with no soft edge: seen edge on, a soft one throws spikes.
fn panel(painter: &Painter, camera: &Camera, of: [P; 4], color: Color32) {
    let mut mesh = Mesh::default();
    of.iter().for_each(|&p| mesh.colored_vertex(camera.point(p), color));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// A line `wide` units of the room across.
fn line(painter: &Painter, camera: &Camera, of: &[P], wide: f32, color: Color32, closed: bool) {
    let at = points(camera, of);
    let middle = of.get(of.len() / 2).copied().unwrap_or([0.0; 3]);
    let stroke = Stroke::new((wide * camera.scale(middle)).max(0.8), color);
    painter.add(if closed { Shape::closed_line(at, stroke) } else { Shape::line(at, stroke) });
}

/// A line that shines.
fn neon(painter: &Painter, camera: &Camera, of: &[P], wide: f32, color: Color32, closed: bool) {
    for (times, much) in [(6.0, 0.06), (3.6, 0.12), (2.0, 0.22)] {
        line(painter, camera, of, wide * times, light(color, much), closed);
    }
    line(painter, camera, of, wide, color, closed);
}

/// A soft round of colour: `color` in the middle, nothing at the edge.
fn glow(painter: &Painter, middle: Pos2, edge: Vec<Pos2>, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, color);
    edge.iter().for_each(|&p| mesh.colored_vertex(p, Color32::TRANSPARENT));
    let n = edge.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// A circle lying flat.
fn flat_circle(x: f32, y: f32, z: f32, rx: f32, rz: f32) -> Vec<P> {
    (0..40).map(|i| {
        let a = i as f32 / 40.0 * std::f32::consts::TAU;
        [x + a.cos() * rx, y, z + a.sin() * rz]
    }).collect()
}

/// A neon block: `min` its lowest far left corner, in squares of `cell`.
fn block(painter: &Painter, camera: &Camera, min: P, size: P, cell: f32, color: Color32) {
    let [x, y, z] = min;
    let [w, h, d] = size;
    let (right, top, near) = (x + w, y + h, z + d);
    let face = |much: f32| ground().lerp_to_gamma(color, much);
    let edge = color.gamma_multiply(0.75);
    let grid = color.gamma_multiply(0.4);
    let steps = |long: f32| ((long / cell).round() as usize).max(1);
    // One face: its corner, and its two sides.
    let side = |corner: P, a: P, b: P, much: f32| {
        let at = |s: f32, t: f32| [corner[0] + a[0] * s + b[0] * t, corner[1] + a[1] * s + b[1] * t, corner[2] + a[2] * s + b[2] * t];
        let corners = [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)];
        panel(painter, camera, corners, face(much));
        // Seen all but edge on, its lines would only throw spikes.
        let shown = points(camera, &corners);
        if (shown[0].x - shown[1].x).abs().max((shown[0].y - shown[1].y).abs()) < 4.0 {
            return;
        }
        let long = |v: P| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        for i in 1..steps(long(a)) {
            let s = i as f32 / steps(long(a)) as f32;
            line(painter, camera, &[at(s, 0.0), at(s, 1.0)], 0.012, grid, false);
        }
        for i in 1..steps(long(b)) {
            let t = i as f32 / steps(long(b)) as f32;
            line(painter, camera, &[at(0.0, t), at(1.0, t)], 0.012, grid, false);
        }
        for i in 0..4 {
            line(painter, camera, &[corners[i], corners[(i + 1) % 4]], 0.022, edge, false);
        }
    };
    if camera.x() < x {
        side([x, y, z], [0.0, 0.0, d], [0.0, h, 0.0], 0.2);
    } else if camera.x() > right {
        side([right, y, near], [0.0, 0.0, -d], [0.0, h, 0.0], 0.2);
    }
    side([x, y, near], [w, 0.0, 0.0], [0.0, h, 0.0], 0.3);
    side([x, top, near], [w, 0.0, 0.0], [0.0, 0.0, -d], 0.46);
}

/// The chips' colours, by what they are worth.
fn chip_color(which: usize) -> Color32 {
    [pal::run(), pal::mint(), pal::coral(), pal::violet(), pal::amber()][which % 5]
}

/// A pile of chips standing on `at`, `r` units round, from the bottom up.
fn chips(painter: &Painter, camera: &Camera, at: P, r: f32, pile: &[usize]) {
    let thick = r * 0.3;
    for (i, &which) in pile.iter().enumerate() {
        let (low, high) = (at[1] + i as f32 * thick, at[1] + (i as f32 + 0.92) * thick);
        let color = chip_color(which);
        let under = flat_circle(at[0], low, at[2], r, r);
        let over = flat_circle(at[0], high, at[2], r, r);
        let side = ground().lerp_to_gamma(color, 0.55);
        fill(painter, camera, &under, side);
        // The half of the edge that is seen (z towards the player).
        for j in 0..20 {
            panel(painter, camera, [over[j], over[j + 1], under[j + 1], under[j]], if j % 5 < 2 { pal::warm_white().gamma_multiply(0.8) } else { side });
        }
        fill(painter, camera, &over, color);
        line(painter, camera, &flat_circle(at[0], high, at[2], r * 0.62, r * 0.62), r * 0.09, pal::warm_white().gamma_multiply(0.7), true);
    }
}

// ------------------------------------------------- Flat pictures, laid down ---

/// Shapes as meshes.
fn meshes(ctx: &Context, shape: Shape) -> Vec<Mesh> {
    ctx.tessellate(vec![ClippedShape::new(Rect::EVERYTHING, shape)], ctx.pixels_per_point())
        .into_iter()
        .filter_map(|p| match p.primitive {
            Primitive::Mesh(mesh) => Some(mesh),
            Primitive::Callback(_) => None,
        })
        .collect()
}

/// A textured square of four corners cut fine, so that its picture follows the
/// perspective.
fn cut_fine(mesh: &mut Mesh) {
    const CUTS: u32 = 6;
    if mesh.vertices.len() != 4 {
        return;
    }
    let quad = mesh.vertices.clone();
    let mut by_place = quad.clone();
    by_place.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y).then(a.pos.x.total_cmp(&b.pos.x)));
    let (mut top, mut foot) = ([by_place[0], by_place[1]], [by_place[2], by_place[3]]);
    top.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
    foot.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
    mesh.vertices.clear();
    mesh.indices.clear();
    for j in 0..=CUTS {
        for i in 0..=CUTS {
            let (s, t) = (i as f32 / CUTS as f32, j as f32 / CUTS as f32);
            let mut v = top[0];
            v.pos = top[0].pos.lerp(top[1].pos, s).lerp(foot[0].pos.lerp(foot[1].pos, s), t);
            v.uv = top[0].uv.lerp(top[1].uv, s).lerp(foot[0].uv.lerp(foot[1].uv, s), t);
            mesh.vertices.push(v);
        }
    }
    for j in 0..CUTS {
        for i in 0..CUTS {
            let a = j * (CUTS + 1) + i;
            let b = a + CUTS + 1;
            mesh.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
}

/// Whatever `draw` paints flat, moved point by point as `to` says.
fn laid(painter: &Painter, draw: impl FnOnce(&Painter), to: impl Fn(Pos2) -> Pos2) {
    let ctx = painter.ctx().clone();
    let layer = painter.layer_id();
    let next = || ctx.graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
    let from = next();
    draw(painter);
    let until = next();
    for i in from..until {
        let mut taken = Shape::Noop;
        ctx.graphics_mut(|g| g.entry(layer).mutate_shape(ShapeIdx(i), |s| taken = std::mem::replace(&mut s.shape, Shape::Noop)));
        let mut moved: Vec<Shape> = Vec::new();
        let ready = match taken {
            Shape::Mesh(mesh) => {
                let mut mesh = Arc::unwrap_or_clone(mesh);
                cut_fine(&mut mesh);
                vec![mesh]
            }
            other => meshes(&ctx, other),
        };
        for mut mesh in ready {
            mesh.vertices.iter_mut().for_each(|v| v.pos = to(v.pos));
            moved.push(Shape::mesh(mesh));
        }
        ctx.graphics_mut(|g| g.entry(layer).mutate_shape(ShapeIdx(i), |s| s.shape = Shape::Vec(moved)));
    }
}

/// How a card stands.
#[derive(Clone, Copy)]
enum Stands {
    /// On the cloth, turned by so much.
    Flat(f32),
    /// Upright, facing the player, leaning by so much.
    Up(f32),
}

/// A card of the player's own deck, its middle at `at`, `wide` units across.
fn card(painter: &Painter, camera: &Camera, look: &Look, at: P, wide: f32, stands: Stands, which: (u8, u8)) {
    let (rank, suit) = which;
    let card = Card(suit * 13 + rank - 1);
    let middle = camera.point(at);
    let per_unit = camera.scale(at);
    let size = vec2(wide, wide * 1.4) * per_unit;
    let rect = Rect::from_center_size(middle, size);
    let draw = |painter: &Painter| {
        if !decks::paint_face_covered(painter, rect, look, card.face(), card.suit(), false, sprite::Pose::default()) {
            painter.extend(cards::shapes(painter, rect, size.x / 84.0, Some(card), cards::Cover::No, look.camo));
        }
    };
    laid(painter, draw, |p| {
        let d = (p - middle) / per_unit;
        match stands {
            Stands::Flat(turn) => {
                let (s, c) = turn.sin_cos();
                camera.point([at[0] + d.x * c - d.y * s, at[1], at[2] + d.x * s + d.y * c])
            }
            Stands::Up(lean) => {
                let (s, c) = lean.sin_cos();
                camera.point([at[0] + d.x * c - d.y * s, at[1] - d.x * s - d.y * c, at[2]])
            }
        }
    });
}

/// Words lying on the cloth, their middle at `at`, `tall` units high, turned.
fn printed(painter: &Painter, camera: &Camera, at: P, tall: f32, turn: f32, words: &str, color: Color32) {
    let middle = camera.point(at);
    let per_unit = camera.scale(at);
    let size = tall * per_unit;
    if size < 5.0 {
        return;
    }
    let (s, c) = turn.sin_cos();
    laid(
        painter,
        |painter| {
            painter.text(middle, Align2::CENTER_CENTER, words, mono_bold(size), color);
        },
        |p| {
            let d = (p - middle) / per_unit;
            camera.point([at[0] + d.x * c - d.y * s, at[1], at[2] + d.x * s + d.y * c])
        },
    );
}

// ------------------------------------------------------------- The table ---

#[derive(Clone, Copy, PartialEq)]
enum Shaped {
    /// Igloo 21's: a straight back and a deep round front.
    Blackjack,
    /// Hold'em's long oval.
    Oval,
}

/// The outline of a table `w` by `d`, `inset` inside its edge, as `(x, z)`.
fn outline(shaped: Shaped, w: f32, d: f32, inset: f32) -> Vec<[f32; 2]> {
    let (x, y) = (w / 2.0 - inset, d / 2.0 - inset);
    let mut out: Vec<[f32; 2]> = Vec::new();
    let mut curve = |from: [f32; 2], mid: [f32; 2], to: [f32; 2], steps: usize| {
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            out.push([u * u * from[0] + 2.0 * u * t * mid[0] + t * t * to[0], u * u * from[1] + 2.0 * u * t * mid[1] + t * t * to[1]]);
        }
    };
    match shaped {
        Shaped::Blackjack => {
            let front = (d * 0.3).clamp(0.2, 1.25) - inset;
            let front = front.max(0.2);
            let back = ((d * 0.11).min(0.45) - inset * 0.5).max(0.1);
            curve([x - back, -y], [x, -y], [x, -y + back], 6);
            curve([x, y - front], [x, y], [x - front, y], 12);
            curve([-x + front, y], [-x, y], [-x, y - front], 12);
            curve([-x, -y + back], [-x, -y], [-x + back, -y], 6);
        }
        Shaped::Oval => {
            let k = y.min(x * 0.62);
            for (middle, from) in [(x - k, -0.5), (-x + k, 0.5)] {
                for i in 0..=24 {
                    let a = (from + i as f32 / 24.0) * std::f32::consts::PI;
                    out.push([middle + a.cos() * k, a.sin() * y]);
                }
            }
        }
    }
    out
}

/// Pixels of the cloth's picture to a unit of the room.
const WOVEN: f32 = 150.0;

type Weaving = Arc<Mutex<Option<Option<Vec<u8>>>>>;

#[derive(Clone)]
enum Woven {
    Being(Weaving),
    Done(Option<TextureHandle>),
}

/// The real felt for this cloth, painted once, aside.
fn woven(ctx: &Context, shaped: Shaped, outline: &[[f32; 2]]) -> Option<TextureHandle> {
    let cloth = felt::Cloth {
        outline: outline.iter().map(|p| [(p[0] + WIDE / 2.0) * WOVEN, (p[1] + DEEP / 2.0) * WOVEN]).collect(),
        cx: WIDE / 2.0 * WOVEN,
        top: RIM * WOVEN,
        bottom: (DEEP - RIM) * WOVEN,
        half: (WIDE / 2.0 - RIM) * WOVEN,
        q: 1.0,
        focus: DEEP * 0.5 * WOVEN,
    };
    let id = Id::unique(("room-felt", shaped == Shaped::Oval));
    let kept: Option<Woven> = ctx.data(|d| d.get_temp(id));
    match kept {
        Some(Woven::Done(texture)) => texture,
        Some(Woven::Being(painting)) => {
            let done = painting.lock().ok().and_then(|mut p| p.take())?;
            let [_, _, w, h] = cloth.bounds();
            let texture = done.map(|p| ctx.load_texture("room-felt", ColorImage::from_rgba_premultiplied([w.round() as usize, h.round() as usize], &p), TextureOptions::LINEAR));
            ctx.data_mut(|d| d.insert_temp(id, Woven::Done(texture.clone())));
            texture
        }
        None => {
            let painting: Weaving = Arc::default();
            ctx.data_mut(|d| d.insert_temp(id, Woven::Being(painting.clone())));
            let [_, _, w, h] = cloth.bounds();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let picture = felt::paint(&cloth, [w.round() as u32, h.round() as u32]);
                if let Ok(mut p) = painting.lock() {
                    *p = Some(picture);
                }
                repaint.request_repaint();
            });
            None
        }
    }
}

/// A table standing at `at` on the floor, `w` by `d` and `h` high, edged in
/// its game's colour.
#[allow(clippy::too_many_arguments)]
fn table(painter: &Painter, camera: &Camera, at: [f32; 2], w: f32, d: f32, h: f32, shaped: Shaped, color: Color32, felt: [Color32; 2], real: bool) {
    let place = |ring: &[[f32; 2]], y: f32| ring.iter().map(|p| [at[0] + p[0], y, at[1] + p[1]]).collect::<Vec<P>>();
    let rim = if w > 5.0 { RIM } else { 0.24 };
    let outer = outline(shaped, w, d, 0.0);
    let inner = outline(shaped, w, d, rim);
    let thick = if real { THICK } else { THICK * 0.8 };
    let body = rgb(0x16256a);

    // Its shadow, and its foot.
    let shade = flat_circle(at[0], 0.02, at[1], w * 0.62, d * 0.75);
    glow(painter, camera.point([at[0], 0.02, at[1]]), points(camera, &shade), Color32::from_black_alpha(170));
    let foot = d * 0.22;
    let (low, high) = (flat_circle(at[0], 0.0, at[1], foot * 1.3, foot * 1.3), flat_circle(at[0], h - thick, at[1], foot, foot));
    let post = ground().lerp_to_gamma(blue(), 0.12);
    fill(painter, camera, &low, post);
    for j in 0..20 {
        panel(painter, camera, [high[j], high[j + 1], low[j + 1], low[j]], post);
    }

    // The side, then the top over it.
    let (over, under) = (place(&outer, h), place(&outer, h - thick));
    fill(painter, camera, &under, body);
    for i in 0..over.len() {
        let j = (i + 1) % over.len();
        panel(painter, camera, [over[i], over[j], under[j], under[i]], body);
    }
    neon(painter, camera, &under, 0.022, rgb(0x46549c), true);
    fill(painter, camera, &over, rgb(0x14225e));
    // The rim is laid in tiles.
    for i in 0..48 {
        let a = over[i * over.len() / 48];
        let b = inner.iter().map(|p| [at[0] + p[0], h, at[1] + p[1]]).min_by(|p: &P, q: &P| {
            let far = |p: &P| (p[0] - a[0]).powi(2) + (p[2] - a[2]).powi(2);
            far(p).total_cmp(&far(q))
        });
        if let Some(b) = b {
            line(painter, camera, &[a, b], 0.012, blue().gamma_multiply(0.45), false);
        }
    }

    // The cloth: its colour, lit from the middle, and the real weave over it.
    let cloth = place(&inner, h + 0.002);
    let [lamp, deep] = felt;
    let mut mesh = Mesh::default();
    let middle = camera.point([at[0], h, at[1] - d * 0.1]);
    mesh.colored_vertex(middle, lamp);
    cloth.iter().for_each(|&p| mesh.colored_vertex(camera.point(p), deep));
    let n = cloth.len() as u32;
    (0..n).for_each(|i| mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n));
    painter.add(Shape::mesh(mesh));
    if real {
        if let Some(texture) = woven(painter.ctx(), shaped, &inner) {
            let [left, top, right, foot] = inner.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            const ACROSS: u32 = 40;
            const BACK: u32 = 24;
            let mut mesh = Mesh::with_texture(texture.id());
            for j in 0..=BACK {
                for i in 0..=ACROSS {
                    let (s, t) = (i as f32 / ACROSS as f32, j as f32 / BACK as f32);
                    let p = [at[0] + left + (right - left) * s, h + 0.004, at[1] + top + (foot - top) * t];
                    mesh.vertices.push(egui::epaint::Vertex { pos: camera.point(p), uv: pos2(s, t), color: Color32::WHITE });
                }
            }
            for j in 0..BACK {
                for i in 0..ACROSS {
                    let a = j * (ACROSS + 1) + i;
                    let b = a + ACROSS + 1;
                    mesh.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
            painter.add(Shape::mesh(mesh));
        }
    }
    neon(painter, camera, &place(&inner, h + 0.006), 0.035, color, true);
    neon(painter, camera, &over, 0.035, rgb(0xa9b8ff), true);
}

// ----------------------------------------------------------- What lies on it ---

/// A thing on the table, painted when its turn comes: far things first.
struct Thing<'a> {
    far: f32,
    paint: Box<dyn FnOnce(&Painter) + 'a>,
}

fn put<'a>(list: &mut Vec<Thing<'a>>, far: f32, paint: impl FnOnce(&Painter) + 'a) {
    list.push(Thing { far, paint: Box::new(paint) });
}

/// How far above its place thing `i` still is, `since` seconds after laying.
fn above(since: f64, i: usize, moves: bool) -> Option<f32> {
    let k = ((since - i as f64 * 0.035) / FALL) as f32;
    match () {
        _ if !moves || k >= 1.0 => Some(0.0),
        _ if k <= 0.0 => None,
        _ if k < 0.75 => Some((1.0 - (k / 0.75).powi(2)) * 1.4),
        _ => Some(((k - 0.75) / 0.25 * std::f32::consts::PI).sin() * 0.084),
    }
}

/// Is what was laid still on its way?
pub fn falling(since: f64, moves: bool) -> bool {
    moves && since < FALL + 0.4
}

/// Which table and which lie a game has.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Igloo21,
    Pot,
    Holdem,
    Plinko,
    Other,
}

fn kind(choice: Choice) -> Kind {
    match choice {
        Choice::Page(Page::Igloo21) => Kind::Igloo21,
        Choice::Table(NightGame::Igloo21) => Kind::Pot,
        Choice::Page(Page::Holdem) => Kind::Holdem,
        Choice::Page(Page::Plinko) => Kind::Plinko,
        _ => Kind::Other,
    }
}

/// The felt's print: where the bets go.
fn print(painter: &Painter, camera: &Camera, kind: Kind) {
    let ink = pal::text().gamma_multiply(0.55);
    let y = HIGH + 0.008;
    let z = -0.3;
    let word = match kind {
        Kind::Igloo21 => "YOUR BET",
        Kind::Pot => "THE POT",
        _ => return,
    };
    line(painter, camera, &flat_circle(0.0, y, z, 0.34, 0.34), 0.016, ink, true);
    printed(painter, camera, [0.0, y, z], 0.095, 0.0, word, ink);
}

/// A board of pegs standing on `at`, `wide` units across.
fn plinko(painter: &Painter, camera: &Camera, at: P, wide: f32, t: f64, moves: bool) {
    let tall = wide * 1.15;
    let [x, y, z] = at;
    let (left, right, top) = (x - wide / 2.0, x + wide / 2.0, y + tall);
    let face = [[left, y, z], [right, y, z], [right, top, z], [left, top, z]];
    fill(painter, camera, &face, ground().lerp_to_gamma(pal::violet(), 0.12));
    neon(painter, camera, &face, wide * 0.02, pal::violet(), true);
    for row in 0..6 {
        for i in 0..row + 3 {
            let px = x + (i as f32 - (row + 2) as f32 / 2.0) * wide * 0.11;
            let py = top - tall * (0.14 + 0.105 * row as f32);
            painter.circle_filled(camera.point([px, py, z]), (wide * 0.018 * camera.scale(at)).max(0.8), pal::text());
        }
    }
    for (i, slot) in [pal::coral(), pal::amber(), pal::mint(), pal::run(), pal::mint(), pal::amber(), pal::coral()].into_iter().enumerate() {
        let from = left + wide * (0.05 + 0.9 * i as f32 / 7.0);
        let to = from + wide * 0.11;
        fill(painter, camera, &[[from, y + tall * 0.05, z], [to, y + tall * 0.05, z], [to, y + tall * 0.13, z], [from, y + tall * 0.13, z]], slot);
    }
    // The chip on its way down.
    let p = if moves { (t / 1.6).fract() as f32 } else { 0.0 };
    let swing = (p * 5.0 * std::f32::consts::PI).sin() * wide * 0.09 * p;
    let chip = [x + swing, top - tall * (0.07 + 0.73 * p * p), z];
    painter.circle_filled(camera.point(chip), wide * 0.04 * camera.scale(at), pal::amber());
}

/// A game's own block, standing on its ring at `at`; `size` 1 as drawn.
#[allow(clippy::too_many_arguments)]
fn emblem<'a>(camera: &'a Camera, look: &'a Look, kind: Kind, color: Color32, at: P, size: f32, t: f64, moves: bool) -> impl FnOnce(&Painter) + 'a {
    move |painter| {
        let [x, y, z] = at;
        if kind == Kind::Plinko {
            plinko(painter, camera, at, 1.0 * size, t, moves);
            return;
        }
        let (w, h, d) = (0.85 * size, 0.51 * size, 0.68 * size);
        block(painter, camera, [x - w / 2.0, y, z - d / 2.0], [w, h, d], 0.17 * size, color);
        let top = y + h;
        let up = |painter: &Painter, dx: f32, lift: f32, lean: f32, which: (u8, u8)| card(painter, camera, look, [x + dx * size, top + lift * size, z - 0.05 * size], 0.48 * size, Stands::Up(lean), which);
        match kind {
            Kind::Igloo21 => {
                up(painter, -0.19, 0.33, -0.14, (1, 0));
                up(painter, 0.19, 0.33, 0.12, (13, 3));
            }
            Kind::Holdem => {
                up(painter, -0.23, 0.33, -0.12, (12, 2));
                up(painter, 0.23, 0.33, 0.12, (13, 1));
                chips(painter, camera, [x + 0.02 * size, top, z + 0.22 * size], 0.12 * size, &[3, 3, 3, 3]);
            }
            Kind::Pot => {
                chips(painter, camera, [x - 0.24 * size, top, z - 0.05 * size], 0.13 * size, &[2, 2, 2, 2]);
                chips(painter, camera, [x + 0.25 * size, top, z - 0.04 * size], 0.13 * size, &[1, 1, 1, 1, 1]);
                chips(painter, camera, [x, top, z + 0.08 * size], 0.13 * size, &[2, 4, 2, 4, 2, 4, 2]);
            }
            _ => chips(painter, camera, [x, top, z], 0.16 * size, &[0, 1, 2]),
        }
    }
}

/// What the picked game lays out, as far as it is down.
fn lay<'a>(list: &mut Vec<Thing<'a>>, camera: &'a Camera, look: &'a Look, kind: Kind, since: f64, t: f64, moves: bool) {
    let mut nth = 0;
    let mut next = || {
        nth += 1;
        above(since, nth - 1, moves)
    };
    let flat = |list: &mut Vec<Thing<'a>>, down: Option<f32>, x: f32, z: f32, turn: f32, which: (u8, u8)| {
        let Some(up) = down else { return };
        // A hair over one another, in the order they are laid.
        put(list, z, move |painter| card(painter, camera, look, [x, HIGH + 0.02 + up, z], CARD, Stands::Flat(turn), which));
    };
    match kind {
        Kind::Igloo21 => {
            flat(list, next(), -0.42, -1.19, -0.05, (13, 3));
            flat(list, next(), 0.42, -1.19, 0.05, (7, 2));
            flat(list, next(), -0.31, 0.22, -0.1, (1, 0));
            flat(list, next(), 0.33, 0.22, 0.08, (11, 1));
            // The card box, right of the last game, clear of the rim.
            if let Some(up) = next() {
                put(list, -0.57, move |painter| {
                    block(painter, camera, [3.19, HIGH + up, -0.83], [0.78, 0.26, 0.52], 0.13, pal::violet());
                    card(painter, camera, look, [3.58, HIGH + up + 0.27, -0.57], 0.3, Stands::Flat(-0.2), (1, 0));
                });
            }
        }
        Kind::Pot => {
            for (x, z, pile) in [(0.02_f32, 0.5_f32, &[3, 3, 1, 3, 3, 3, 0, 3, 3][..]), (-0.45, -0.05, &[2, 2, 0, 2, 2]), (0.45, -0.06, &[4, 4, 4, 3])] {
                if let Some(up) = next() {
                    put(list, z, move |painter| chips(painter, camera, [x, HIGH + up, z], 0.2, pile));
                }
            }
        }
        Kind::Holdem => {
            for (i, which) in [(1, 0), (10, 3), (11, 1), (12, 2), (4, 0)].into_iter().enumerate() {
                flat(list, next(), (i as f32 - 2.0) * 0.72, -1.2, 0.0, which);
            }
            flat(list, next(), -0.27, 0.3, -0.12, (13, 3));
            flat(list, next(), 0.27, 0.3, 0.1, (13, 2));
        }
        Kind::Plinko => {
            if let Some(up) = next() {
                put(list, 0.1, move |painter| plinko(painter, camera, [0.0, HIGH + up, 0.1], 1.1, t, moves));
            }
        }
        Kind::Other => {}
    }
}

// ------------------------------------------------------------- The room ---

/// The room behind: its colour, a wall of ice blocks and four lamps. No lamp
/// hangs into `clear`, where the words are.
#[allow(clippy::too_many_arguments)]
fn walls(painter: &Painter, camera: &Camera, over: Rect, mood: &Mood, clear: Rect, t: f64, moves: bool) {
    let [near, mid, far] = mood.room;
    painter.rect_filled(over, 0.0, far);
    let middle = pos2(over.center().x, over.top() + over.height() * 0.62);
    let ring = |k: f32| (0..48).map(move |i| {
        let a = i as f32 / 48.0 * std::f32::consts::TAU;
        middle + vec2(a.cos() * over.width() * 1.2 * k, a.sin() * over.height() * 0.9 * k)
    });
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, near);
    ring(0.45).for_each(|p| mesh.colored_vertex(p, mid));
    ring(1.0).for_each(|p| mesh.colored_vertex(p, far));
    for i in 0..48u32 {
        let j = (i + 1) % 48;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 49 + i, 49 + j);
        mesh.add_triangle(1 + i, 49 + j, 1 + j);
    }
    painter.add(Shape::mesh(mesh));
    // The blue of the floor.
    let floor = flat_circle(0.0, 0.0, 0.0, 20.0, 15.0);
    glow(painter, camera.point([0.0, 0.0, 0.0]), points(camera, &floor), Color32::from_rgba_unmultiplied(46, 66, 150, 140));

    // Blocks of ice round the back, lit in the game's colour.
    let lit = |color: Color32, much: f32| {
        let part = |i: usize| (f32::from(color.to_array()[i]) * mood.wall[i] * much).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgba_premultiplied(part(0), part(1), part(2), (much.min(1.0) * 255.0) as u8)
    };
    let step = 0.098_f32;
    for j in 0..12_i32 {
        let round = 13.0 - ((j as f32 - 4.0).max(0.0)).powi(2) * 0.16;
        let fade = 0.2 + j as f32 * 0.04;
        for n in -22..=22_i32 {
            let a = (n as f32 + if j % 2 == 0 { 0.0 } else { 0.5 }) * step;
            let (s, c) = a.sin_cos();
            let low = j as f32 * 1.22;
            let corner = |across: f32, up: f32| [s * round + c * across, low + up, -c * round + s * across];
            let face = [corner(-0.55, 0.07), corner(0.55, 0.07), corner(0.55, 1.15), corner(-0.55, 1.15)];
            let own = if (n + j * 3).rem_euclid(7) == 0 { rgb(0x6a55d8) } else { rgb(0x2e52c8) };
            fill(painter, camera, &face, lit(own, 0.34 * (1.0 - fade)));
            line(painter, camera, &face, 0.075, lit(own, 0.85 * (1.0 - fade)), true);
        }
    }
    for (i, (x, y, z, color)) in [(-4.3_f32, 3.4_f32, -4.0_f32, pal::amber()), (4.3, 3.4, -4.0, pal::cards()), (-8.0, 2.8, -1.0, pal::run()), (8.0, 2.8, -1.0, pal::violet())].into_iter().enumerate() {
        // A lamp the window's edge would cut, or that would hang into the words,
        // is left out, and its twin with it.
        let whole = |side: f32| {
            let at = camera.point([side, y, z]);
            // The words have their mirror image on the right.
            let mirrored = pos2(2.0 * over.center().x - at.x, at.y);
            let lamp = |at: Pos2| Rect::from_center_size(at, egui::Vec2::splat(0.9 * camera.scale([side, y, z])));
            over.shrink(0.8 * camera.scale([side, y, z])).contains(at) && !lamp(at).intersects(clear) && !lamp(mirrored).intersects(clear)
        };
        if !(whole(x.abs()) && whole(-x.abs())) {
            continue;
        }
        let swing = if moves { (t as f32 * 0.7 + x).sin() * 0.06 } else { 0.0 };
        let x = x + swing;
        line(painter, camera, &[[x - swing, y + 6.0, z], [x, y + 0.2, z]], 0.015, blue().gamma_multiply(0.4), false);
        let at = camera.point([x, y, z]);
        kit::fit::pool(painter, at, egui::Vec2::splat(1.3 * camera.scale([x, y, z])), light(color, 0.28 + 0.02 * (i % 2) as f32));
        block(painter, camera, [x - 0.21, y - 0.21, z - 0.21], [0.42, 0.42, 0.42], 0.14, color);
    }
}

/// Snow, falling slowly.
fn snow(painter: &Painter, over: Rect, t: f64) {
    let part = |i: u32, salt: u32| (i.wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(40_503)) >> 8) % 1000;
    for i in 0..90 {
        let speed = 0.012 + part(i, 1) as f64 * 0.000_03;
        let y = (part(i, 2) as f64 / 1000.0 + t * speed).fract() as f32;
        let x = part(i, 3) as f32 / 1000.0 + (t as f32 * 0.4 + i as f32).sin() * 0.004;
        painter.circle_filled(over.min + vec2(x * over.width(), y * over.height()), 1.0 + (part(i, 4) % 3) as f32 * 0.5, pal::text().gamma_multiply(0.22));
    }
}

/// The two tables behind his.
fn behind(painter: &Painter, camera: &Camera) {
    for (x, shaped, color) in [(-6.1, Shaped::Oval, pal::violet()), (6.1, Shaped::Blackjack, pal::coral())] {
        let felt = MOODS[if shaped == Shaped::Oval { 2 } else { 1 }].cloth;
        table(painter, camera, [x, -7.4], 4.4, 2.5, 1.0, shaped, color, felt, false);
        let y = 1.02;
        for (i, dx) in [-0.62_f32, -0.31, 0.0, 0.31, 0.62].into_iter().enumerate() {
            let face = [[x + dx - 0.12, y, -7.75], [x + dx + 0.12, y, -7.75], [x + dx + 0.12, y, -7.35], [x + dx - 0.12, y, -7.35]];
            fill(painter, camera, &face, ground().lerp_to_gamma(blue(), 0.1));
            line(painter, camera, &face, 0.018, pal::muted(), true);
            let mark = [x + dx, y, -7.5];
            fill(painter, camera, &flat_circle(mark[0], y, mark[2], 0.05, 0.05), chip_color(i));
        }
        chips(painter, camera, [x - 1.2, 1.0, -7.2], 0.13, &[1, 1, 1]);
        chips(painter, camera, [x + 1.2, 1.0, -7.2], 0.13, &[2, 2]);
    }
}

/// The room, his table and everything on it, in `area`; the wall behind fills
/// `over`. Returns where each game's block stands on the window.
pub fn draw(ui: &egui::Ui, camera: &Camera, over: Rect, clear: Rect, stage: &Stage) -> Vec<Rect> {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().with_clip_rect(over.intersect(ui.clip_rect()));
    let t = if stage.moves { ui.input(|i| i.time) } else { 0.0 };
    let moving = stage.moves && kit::smooth::watched(&ctx);
    if moving {
        kit::smooth::next(&ctx);
    }
    let picked = stage.games.get(stage.chosen);
    let color = picked.map_or_else(pal::violet, |g| g.color);
    let chosen = picked.map_or(Kind::Other, |g| kind(g.choice));
    let mood = mood(&ctx, chosen, stage.moves);

    walls(&painter, camera, over, &mood, clear, t, stage.moves);
    behind(&painter, camera);
    // The light on the floor.
    let floor = flat_circle(0.0, 0.03, -0.4, 9.5, 5.5);
    glow(&painter, camera.point([0.0, 0.03, -0.4]), points(camera, &floor), light(color, 0.17));

    // Mr. Walrus, behind the table, which is painted over him.
    let foot = camera.point(WALRUS);
    let scale = camera.scale(WALRUS) * 3.05 / 13.0;
    // Only standing: his nod still lifts a flipper, which Thomas reads as a salute.
    // Held as he stands, and only breathing: his idle and his pastimes lift an
    // arm now and then, which Thomas reads as a salute.
    let breath = 1.0 + (t as f32 * 1.6).sin() * 0.004;
    igloo_art::paint_walrus_move(&painter, foot, scale * breath, 0.0, "idle", 0.0, false);

    // The buddy, on a block of ice of its own.
    let perch = [-6.15, HIGH, -1.1];
    block(&painter, camera, [perch[0] - 0.45, HIGH - 0.3, perch[2] - 0.45], [0.9, 0.3, 0.9], 0.3, pal::run());
    let ground_at = camera.point(perch);
    let size = camera.scale(perch) * 1.7;
    let stands = buddy::standing(&stage.dressed, ground_at, size);
    art::paint_buddy(&painter, &stage.dressed, stands, size, crate::shell::games::at_the_table(ui, stage.moves));

    let shaped = if chosen == Kind::Holdem { Shaped::Oval } else { Shaped::Blackjack };
    table(&painter, camera, [0.0, 0.0], WIDE, if shaped == Shaped::Oval { DEEP * 0.92 } else { DEEP }, HIGH, shaped, color, mood.cloth, true);
    print(&painter, camera, chosen);

    let spots = places(stage.games.len());
    for (i, (game, spot)) in stage.games.iter().zip(&spots).enumerate() {
        let ring = flat_circle(spot[0], HIGH + 0.012, spot[1], 0.45, 0.45);
        let color = if game.open { game.color } else { game.color.gamma_multiply(0.35) };
        if i == stage.chosen {
            neon(&painter, camera, &ring, 0.05, color, true);
        } else {
            line(&painter, camera, &ring, 0.04, color, true);
        }
    }

    let mut list: Vec<Thing> = Vec::new();
    let mut hits = Vec::new();
    for (i, (game, spot)) in stage.games.iter().zip(&spots).enumerate() {
        let on = i == stage.chosen;
        let kind = kind(game.choice);
        let lift = if on { 0.16 + if stage.moves { (t as f32 * 2.4).sin() * 0.05 } else { 0.0 } } else { 0.0 };
        let size = if on { 0.7 } else { 0.63 } * if stage.small { 1.25 } else { 1.0 };
        let [x, z] = *spot;
        let low = camera.point([x, HIGH, z + 0.4]);
        let high = camera.point([x, HIGH + 1.3, z]);
        // Narrow enough that neighbours never share a point.
        let half = camera.scale([x, HIGH, z]) * 0.45;
        hits.push(Rect::from_min_max(pos2(low.x - half, high.y), pos2(low.x + half, low.y)));
        // Picked, Plinko's board is the big one in the middle.
        if on && kind == Kind::Plinko {
            continue;
        }
        put(&mut list, z, emblem(camera, &stage.cards, kind, game.color, [x, HIGH + lift, z], size, t, stage.moves));
    }
    let since = if moving { stage.since } else { f64::MAX };
    if stage.games.len() <= FEW {
        lay(&mut list, camera, &stage.cards, chosen, since, t, stage.moves);
    }
    list.sort_by(|a, b| a.far.total_cmp(&b.far));
    for thing in list {
        (thing.paint)(&painter);
    }
    if stage.moves {
        snow(&painter, over, t);
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cards, chips and blocks stay on the cloth, never on the rim or past it.
    #[test]
    fn the_games_stand_inside_the_rim() {
        for shaped in [Shaped::Blackjack, Shaped::Oval] {
            let d = if shaped == Shaped::Oval { DEEP * 0.92 } else { DEEP };
            let cloth = outline(shaped, WIDE, d, RIM);
            let inside = |x: f32, z: f32| {
                let mut inside = false;
                for i in 0..cloth.len() {
                    let (a, b) = (cloth[i], cloth[(i + 1) % cloth.len()]);
                    if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
                        inside = !inside;
                    }
                }
                inside
            };
            for n in 1..=13 {
                for [x, z] in places(n) {
                    for (dx, dz) in [(0.46, 0.0), (-0.46, 0.0), (0.0, 0.46), (0.0, -0.46)] {
                        assert!(inside(x + dx, z + dz), "{n} games: {x} {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn he_sits_behind_the_table() {
        const { assert!(WALRUS[2] < -DEEP / 2.0 - 1.5) };
    }

    #[test]
    fn a_laid_thing_falls_and_lands() {
        assert_eq!(above(0.0, 3, true), None);
        assert!(above(0.1, 0, true).unwrap() > 1.0);
        assert_eq!(above(1.0, 3, true), Some(0.0));
        assert_eq!(above(0.0, 3, false), Some(0.0));
    }
}

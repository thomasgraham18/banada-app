//! Light that moves inside ice: added over a picture wherever its mask says
//! there is ice (white; grey is thinner; black is none). The mask is the same
//! size and framing as the picture. One textured grid for each thing, so it
//! costs next to nothing on any graphics card.

use eframe::egui::{
    epaint::{Mesh, Vertex},
    pos2, vec2, Color32, ColorImage, Context, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2,
};

use crate::smooth::{self, Graphics};

/// Squares across and down, at most.
const GRID: u32 = 32;

/// Squares for a picture `wide` points across. Below High end one about every
/// 12 points: the light is soft, so it looks the same for a third of the work.
fn grid(wide: f32) -> u32 {
    if smooth::graphics() == Graphics::HighEnd {
        GRID
    } else {
        ((wide / 12.0) as u32).clamp(10, 20)
    }
}
/// Glints showing at once, at most.
const GLINTS: usize = 3;

/// The village's two flat pieces of ice, lit their own way: soft patches that
/// drift under the surface, no glints.
#[derive(Clone, Copy)]
pub(crate) enum Pond {
    Rink,
    Hole,
}

/// Seconds for a patch to go once round.
const ROUND: f32 = 8.0;

#[derive(Clone)]
pub struct Ice {
    pond: Option<Pond>,
    mask: TextureHandle,
    /// Places on the ice where a glint may sit, as shares of the picture.
    spots: Vec<Vec2>,
}

impl Ice {
    /// From the mask's PNG. `None`: it isn't one.
    pub fn new(ctx: &Context, name: &str, png: &[u8]) -> Option<Ice> {
        let picture = eframe::icon_data::from_png_bytes(png).ok()?;
        let (w, h) = (picture.width as usize, picture.height as usize);
        let grey: Vec<u8> = picture.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        let image = ColorImage::new([w, h], grey.iter().map(|&m| Color32::from_white_alpha(m)).collect());
        // Well inside the ice, spread about: every so often of those that are.
        let step = (w.min(h) / 24).max(1);
        let inside = |x: usize, y: usize| grey[y * w + x] > 200;
        let mut spots = Vec::new();
        for y in (step..h.saturating_sub(step)).step_by(step) {
            for x in (step..w.saturating_sub(step)).step_by(step) {
                if inside(x, y) && inside(x - step, y) && inside(x + step, y) && inside(x, y - step) {
                    spots.push(vec2(x as f32 / w as f32, y as f32 / h as f32));
                }
            }
        }
        Some(Ice { mask: ctx.load_texture(format!("ice-{name}"), image, TextureOptions::LINEAR), spots, pond: None })
    }

    pub(crate) fn pond(self, pond: Pond) -> Ice {
        Ice { pond: Some(pond), spots: Vec::new(), ..self }
    }

    /// Over the picture drawn at `rect`, `time` seconds in. `warm`: the colour
    /// of a fire or lamp inside it. `own`: a number of its own, so that no two
    /// things move together.
    pub fn light(&self, painter: &Painter, rect: Rect, time: f64, warm: Option<Color32>, own: u32) {
        self.light_warped(painter, rect, time, warm, own, Color32::WHITE, &|p| p);
    }

    /// The same, over a picture drawn tinted by `tint` with its corners moved
    /// by `warp`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn light_warped(&self, painter: &Painter, rect: Rect, time: f64, warm: Option<Color32>, own: u32, tint: Color32, warp: &dyn Fn(Pos2) -> Pos2) {
        if !rect.is_positive() || !painter.clip_rect().intersects(rect.expand(rect.width())) {
            return;
        }
        // Both ponds keep one clock, started at nothing.
        let t = (time % 3600.0) as f32 + if self.pond.is_some() { 0.0 } else { chance(own) * 40.0 };
        let mut mesh = Mesh::with_texture(self.mask.id());
        // The sheen on a pond is narrow: fewer squares would break it up.
        let squares = if self.pond.is_some() { GRID } else { grid(rect.width()) };
        for row in 0..=squares {
            for col in 0..=squares {
                let at = vec2(col as f32, row as f32) / squares as f32;
                mesh.vertices.push(Vertex { pos: warp(rect.min + at * rect.size()), uv: pos2(at.x, at.y), color: self.pond.map_or_else(|| light_at(at, t, warm), |p| pond_at(p, at, t)) * tint });
            }
        }
        for row in 0..squares {
            for col in 0..squares {
                let a = row * (squares + 1) + col;
                let b = a + squares + 1;
                mesh.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        painter.add(Shape::mesh(mesh));
        if self.spots.is_empty() {
            return;
        }
        for i in 0..GLINTS {
            let long = 2.6 + 0.7 * i as f32;
            let turn = (t / long + i as f32 * 0.37).floor();
            let part = (t / long + i as f32 * 0.37).fract();
            // Up and gone again in the first third of its turn.
            let on = (part * 3.0).min(1.0);
            let on = (on * std::f32::consts::PI).sin().max(0.0).powi(2);
            if on < 0.03 {
                continue;
            }
            let pick = (chance(own.wrapping_add(turn as u32 * 31 + i as u32 * 7)) * self.spots.len() as f32) as usize;
            let at = warp(rect.min + self.spots[pick.min(self.spots.len() - 1)] * rect.size());
            glint(painter, at, rect.width() * 0.055 * (0.5 + 0.5 * on), on * f32::from(tint.a()) / 255.0);
        }
    }
}

/// Added to what is under it: a colour with no cover.
fn added(rgb: [f32; 3]) -> Color32 {
    let [r, g, b] = rgb.map(|v| v.clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// The pictures are pale, so light only added to them would be lost in white:
/// each layer draws the ice towards its colour instead, and only the sheen adds.
fn light_at(at: Vec2, t: f32, warm: Option<Color32>) -> Color32 {
    let (mut sum, mut cover) = ([0.0f32; 3], 0.0f32);
    let mut over = |c: [f32; 3], much: f32| {
        let much = much.clamp(0.0, 1.0);
        sum = [0, 1, 2].map(|i| c[i] * much + sum[i] * (1.0 - much));
        cover = much + cover * (1.0 - much);
    };
    // Deep in it, colours that drift: blue into teal into violet and back.
    let drift = 0.5 + 0.5 * (at.x * 6.0 + at.y * 3.5 + t * 0.8 + 1.5 * (at.y * 5.0 - t * 0.45).sin()).sin();
    let hue = 0.5 + 0.5 * (at.x * 2.6 - at.y * 2.0 + t * 0.4).sin();
    let teal = [30.0, 215.0, 200.0];
    let violet = [120.0, 105.0, 245.0];
    over([0, 1, 2].map(|i| teal[i] + (violet[i] - teal[i]) * hue), 0.50 * drift * drift);
    // A fire inside: its light through the wall, unsteady.
    if let Some(warm) = warm {
        let flicker = 1.0 + 0.10 * (t * 9.1).sin() + 0.07 * (t * 23.0 + 1.0).sin();
        let from = (at - vec2(0.5, 0.7)) * vec2(1.0, 1.25);
        over([warm.r() as f32, warm.g() as f32, warm.b() as f32], 0.72 * flicker * (-from.length_sq() / 0.09).exp());
    }
    // A sheen that crosses it now and then.
    let crossing = (t / 5.0).fract() * 3.2 - 0.6;
    let off = (at.x * 0.8 + at.y * 0.6 - crossing) / 0.11;
    over([245.0, 252.0, 255.0], 0.75 * (-off * off).exp());
    let [r, g, b] = sum.map(|v| v.clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, (cover * 255.0) as u8)
}

/// `at` is a share of the picture: the patches' places are the picture's own.
fn pond_at(pond: Pond, at: Vec2, t: f32) -> Color32 {
    let (mut sum, mut cover) = ([0.0f32; 3], 0.0f32);
    let mut over = |c: [f32; 3], much: f32| {
        let much = much.clamp(0.0, 1.0);
        sum = [0, 1, 2].map(|i| c[i] * much + sum[i] * (1.0 - much));
        cover = much + cover * (1.0 - much);
    };
    let patch = |x: f32, y: f32, wide: f32, high: f32| (-((at.x - x) / wide).powi(2) - ((at.y - y) / high).powi(2)).exp();
    let turn = t / ROUND * std::f32::consts::TAU;
    let mint = [120.0, 255.0, 214.0];
    match pond {
        Pond::Rink => {
            let a = patch(0.48 + 0.27 * turn.cos(), 0.44 + 0.10 * turn.sin(), 0.18, 0.14);
            over(mint, a * (0.75 + 0.12 * (2.0 * turn).sin()));
            let b = turn + 1.2;
            over([180.0, 156.0, 255.0], 0.62 * patch(0.53 - 0.24 * b.cos(), 0.43 - 0.09 * b.sin(), 0.14, 0.12));
            // A narrow sheen crosses once a round.
            let off = (at.x * 0.564 + at.y * 0.363 + 0.04 - (t / ROUND).fract()) / 0.028;
            over([255.0, 255.0, 255.0], 0.42 * (-off * off).exp());
        }
        Pond::Hole => {
            let b = turn + 2.5;
            over(mint, 0.6 * patch(0.50 + 0.32 * b.cos(), 0.68 + 0.09 * b.sin(), 0.20, 0.09));
        }
    }
    let [r, g, b] = sum.map(|v| v.clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(r, g, b, (cover * 255.0) as u8)
}

/// A small four-pointed star.
fn glint(painter: &Painter, at: Pos2, size: f32, on: f32) {
    let core = added([230.0 * on, 245.0 * on, 255.0 * on]);
    let mut mesh = Mesh::default();
    for d in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
        let side = vec2(-d.y, d.x) * size * 0.16;
        let start = mesh.vertices.len() as u32;
        for (p, c) in [(at + side, core), (at - side, core), (at + d * size, Color32::TRANSPARENT)] {
            mesh.colored_vertex(p, c);
        }
        mesh.add_triangle(start, start + 1, start + 2);
    }
    painter.add(Shape::mesh(mesh));
}

fn chance(n: u32) -> f32 {
    let n = n.wrapping_mul(2_654_435_761) ^ (n >> 3).wrapping_mul(40_503);
    (n.wrapping_mul(1_274_126_177) >> 16) as f32 / 65_535.0
}

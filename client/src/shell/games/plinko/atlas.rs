//! The falling chips: the player's own set, tumbling. Each chip is drawn once
//! a turn into one picture, so that a crowd of them is one mesh.

use std::sync::mpsc;

use eframe::egui::{self, epaint::Mesh, pos2, vec2, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions};

use banada_ui::{camos::Camo, chip_sets::{self, ChipSet}};

use super::brush::turned;

pub const TURNS: usize = 48;
/// The five chips and the big one.
const CHIPS: usize = 6;
const ACROSS: usize = 16;
/// A chip's picture is drawn in this many, the face 112 of them.
const BOX: f32 = 144.0;

fn sample(image: &ColorImage, x: f32, y: f32) -> [f32; 4] {
    let [w, h] = image.size;
    let (x, y) = ((x - 0.5).clamp(0.0, w as f32 - 1.0), (y - 0.5).clamp(0.0, h as f32 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let p = |x: usize, y: usize| image.pixels[y * w + x].to_array().map(f32::from);
    let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
    std::array::from_fn(|i| ((a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy) / 255.0)
}

fn over(under: &mut [f32; 4], top: [f32; 4]) {
    for i in 0..4 {
        under[i] = top[i] + under[i] * (1.0 - top[3]);
    }
}

/// One point of chip turned `a` radians, in the picture's own units from its
/// middle: the dark rim, the side, then the face.
fn point(face: &ColorImage, side: &ColorImage, a: f32, x: f32, y: f32) -> [f32; 4] {
    const R: f32 = 56.0;
    let ry = (a.cos().abs() * R).max(1.0);
    let thick = a.sin().abs() * 17.0;
    let oval = |y: f32| (x / (R + 2.0)).powi(2) + (y / (ry + 2.0)).powi(2) <= 1.0;
    let body = oval(y - thick / 2.0) && y >= thick / 2.0 || oval(y + thick / 2.0) && y <= -thick / 2.0 || x.abs() <= R + 2.0 && y.abs() <= thick / 2.0;
    let mut out = [0.0; 4];
    if body {
        out = [5.0 / 255.0, 8.0 / 255.0, 23.0 / 255.0, 1.0];
    }
    if x.abs() < R {
        let th = (x / R).clamp(-1.0, 1.0).acos();
        let low = th.sin() * ry - thick / 2.0 - 1.0;
        if y >= low && y < low + thick + 1.0 {
            let [w, h] = side.size;
            over(&mut out, sample(side, th / std::f32::consts::TAU * w as f32, (y - low) / (thick + 1.0) * h as f32));
        }
    }
    if body {
        over(&mut out, [5.0 / 255.0 * 0.25, 8.0 / 255.0 * 0.25, 23.0 / 255.0 * 0.25, 0.25]);
    }
    let fy = (y + thick / 2.0) * R / ry;
    if x.abs() < R && fy.abs() < R {
        let [w, h] = face.size;
        over(&mut out, sample(face, (x + R) / (2.0 * R) * w as f32, (fy + R) / (2.0 * R) * h as f32));
    }
    out
}

/// Chip `n` turns round into the square of `side` pixels at `at` of `into`, a
/// picture `wide` pixels across.
fn draw(into: &mut [Color32], wide: usize, at: [usize; 2], side: usize, (face, rim): &(ColorImage, ColorImage), n: usize) {
    let a = n as f32 / TURNS as f32 * std::f32::consts::TAU;
    let k = BOX / side as f32;
    for py in 0..side {
        for px in 0..side {
            let mut sum = [0.0f32; 4];
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = turned(pos2((px as f32 + ox) * k - BOX / 2.0, (py as f32 + oy) * k - BOX / 2.0), Pos2::ZERO, -0.45);
                let c = point(face, rim, a, p.x, p.y);
                (0..4).for_each(|i| sum[i] += c[i] / 4.0);
            }
            let c = sum.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
            into[(at[1] + py) * wide + at[0] + px] = Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3]);
        }
    }
}

/// Where chip `v` at turn `n` lies in the picture.
fn cell(v: usize, n: usize) -> [usize; 2] {
    let i = v * TURNS + n;
    [i % ACROSS, i / ACROSS]
}

/// Every turn of every chip of `set` with `camo` on it, each `side` pixels. A
/// chip to a processor.
pub fn picture(set: Option<ChipSet>, camo: Option<Camo>, side: usize) -> ColorImage {
    let rows = (CHIPS * TURNS).div_ceil(ACROSS);
    let mut out = ColorImage::filled([ACROSS * side, rows * side], Color32::TRANSPARENT);
    let wide = ACROSS * side;
    std::thread::scope(|scope| {
        // Each chip's turns fill whole rows of their own.
        for (v, part) in out.pixels.chunks_mut(wide * (TURNS / ACROSS) * side).enumerate() {
            scope.spawn(move || {
                let Some(chip) = chip_sets::pictures(set, camo, v, (side as f32 * 112.0 / BOX).ceil() as u32) else { return };
                for n in 0..TURNS {
                    let [c, r] = cell(0, n);
                    draw(part, wide, [c * side, r * side], side, &chip, n);
                }
            });
        }
    });
    out
}

/// What a picture of the chips was drawn for.
type Key = (Option<ChipSet>, Option<Camo>, usize);

#[derive(Default)]
pub struct Atlas {
    made: Option<(Key, TextureHandle)>,
    /// Being drawn: up to a second on a slow PC, so never on the page's time.
    coming: Option<(Key, mpsc::Receiver<ColorImage>)>,
}

impl Atlas {
    /// The pictures for `set`, `across` pixels a chip. Until they are drawn,
    /// those there were, if any.
    pub fn texture(&mut self, ctx: &egui::Context, set: Option<ChipSet>, across: f32) -> Option<egui::TextureId> {
        // Few sizes, so that a window being resized doesn't draw them again
        // and again.
        let side = ((across / 24.0).ceil() as usize * 24).clamp(48, 144);
        let key = (set, banada_ui::camos::chips(ctx), side);
        if let Some((key, image)) = self.coming.as_ref().and_then(|c| Some((c.0, c.1.try_recv().ok()?))) {
            self.made = Some((key, ctx.load_texture("plinko-chips", image, TextureOptions::LINEAR)));
            self.coming = None;
        }
        let there = self.made.as_ref().is_some_and(|m| m.0 == key);
        if !there && self.coming.as_ref().is_none_or(|c| c.0 != key) {
            let (done, coming) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = done.send(picture(key.0, key.1, key.2));
                ctx.request_repaint();
            });
            self.coming = Some((key, coming));
        }
        self.made.as_ref().map(|m| m.1.id())
    }
}

/// Add chip `v`, turned `angle`, to `mesh`: `size` points across its box, its
/// middle at `c`, leaning `lean`.
pub fn add(mesh: &mut Mesh, c: Pos2, size: f32, v: usize, angle: f32, lean: f32) {
    let n = ((angle / std::f32::consts::TAU * TURNS as f32).round() as i64).rem_euclid(TURNS as i64) as usize;
    let [col, row] = cell(v.min(CHIPS - 1), n);
    let rows = (CHIPS * TURNS).div_ceil(ACROSS);
    let uv = Rect::from_min_size(pos2(col as f32 / ACROSS as f32, row as f32 / rows as f32), vec2(1.0 / ACROSS as f32, 1.0 / rows as f32));
    let first = mesh.vertices.len() as u32;
    let h = size / 2.0;
    for (dx, dy, u, w) in [(-h, -h, uv.min.x, uv.min.y), (h, -h, uv.max.x, uv.min.y), (h, h, uv.max.x, uv.max.y), (-h, h, uv.min.x, uv.max.y)] {
        let pos = turned(c + vec2(dx, dy), c, lean);
        mesh.vertices.push(egui::epaint::Vertex { pos, uv: pos2(u, w), color: Color32::WHITE });
    }
    mesh.add_triangle(first, first + 1, first + 2);
    mesh.add_triangle(first, first + 2, first + 3);
}

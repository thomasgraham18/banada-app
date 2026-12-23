//! A window-less screen: egui's meshes painted into pixels on the processor.

use std::collections::HashMap;

use eframe::egui::{
    epaint::{ImageData, Primitive, Vertex},
    Color32, ClippedPrimitive, TextureId, TexturesDelta,
};

/// A texture and its halves, halves of halves and so on.
struct Levels(Vec<([usize; 2], Vec<Color32>)>);

impl Levels {
    fn of(size: [usize; 2], pixels: Vec<Color32>) -> Levels {
        let mut levels = vec![(size, pixels)];
        loop {
            let ([w, h], from) = &levels[levels.len() - 1];
            let (w, h) = (*w, *h);
            if w < 2 || h < 2 {
                return Levels(levels);
            }
            let half = [w / 2, h / 2];
            let small = (0..half[0] * half[1])
                .map(|i| {
                    let (x, y) = (2 * (i % half[0]), 2 * (i / half[0]));
                    let four = [from[y * w + x], from[y * w + x + 1], from[(y + 1) * w + x], from[(y + 1) * w + x + 1]];
                    let mean = |c: usize| (four.iter().map(|p| u32::from(p.to_array()[c])).sum::<u32>() / 4) as u8;
                    Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3))
                })
                .collect();
            levels.push((half, small));
        }
    }

    /// Between the four pixels round (u, v), of the level `level`.
    fn at(&self, level: usize, u: f32, v: f32) -> [f32; 4] {
        let ([w, h], pixels) = &self.0[level.min(self.0.len() - 1)];
        let x = (u * *w as f32 - 0.5).clamp(0.0, (*w - 1) as f32);
        let y = (v * *h as f32 - 0.5).clamp(0.0, (*h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(*w - 1), (y0 + 1).min(*h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let [a, b, c, d] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| pixels[y * w + x].to_array());
        std::array::from_fn(|i| {
            let top = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
            let low = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
            (top * (1.0 - fy) + low * fy) / 255.0
        })
    }
}

#[derive(Default)]
pub struct Screen {
    textures: HashMap<TextureId, Levels>,
}

impl Screen {
    /// Take in what egui uploaded this frame.
    pub fn upload(&mut self, delta: &TexturesDelta) {
        for (id, changes) in &delta.set {
            for change in changes {
                let ImageData::Color(image) = &change.image;
                match change.pos {
                    None => {
                        self.textures.insert(*id, Levels::of(image.size, image.pixels.clone()));
                    }
                    Some([left, top]) => {
                        let Some(old) = self.textures.remove(id) else { continue };
                        let (size, mut pixels) = old.0.into_iter().next().expect("the whole picture");
                        for (row, line) in image.pixels.chunks(image.size[0]).enumerate() {
                            let start = (top + row) * size[0] + left;
                            pixels[start..start + line.len()].copy_from_slice(line);
                        }
                        self.textures.insert(*id, Levels::of(size, pixels));
                    }
                }
            }
        }
    }

    /// The meshes over `ground`, one point a pixel: RGBA.
    pub fn paint(&self, size: [usize; 2], ground: Color32, primitives: &[ClippedPrimitive]) -> Vec<u8> {
        let mut out: Vec<[f32; 4]> = vec![ground.to_array().map(|c| f32::from(c) / 255.0); size[0] * size[1]];
        for ClippedPrimitive { clip_rect, primitive } in primitives {
            // The graphics card's own drawing is left out.
            let Primitive::Mesh(mesh) = primitive else { continue };
            let Some(texture) = self.textures.get(&mesh.texture_id) else { continue };
            let clip = [
                clip_rect.left().max(0.0) as usize,
                clip_rect.top().max(0.0) as usize,
                (clip_rect.right().max(0.0) as usize).min(size[0]),
                (clip_rect.bottom().max(0.0) as usize).min(size[1]),
            ];
            for corner in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[corner[i] as usize]);
                triangle(&mut out, size[0], clip, texture, [a, b, c]);
            }
        }
        out.iter().flat_map(|p| p.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect()
    }
}

fn triangle(out: &mut [[f32; 4]], wide: usize, clip: [usize; 4], texture: &Levels, [a, b, c]: [Vertex; 3]) {
    let edge = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let [p, q, r] = [a, b, c].map(|v| (v.pos.x, v.pos.y));
    let area = edge(p, q, r);
    if area.abs() < 1e-6 {
        return;
    }
    // Texture pixels to a screen pixel decide which level is read.
    let ([tw, th], _) = &texture.0[0];
    let spread = edge((a.uv.x, a.uv.y), (b.uv.x, b.uv.y), (c.uv.x, c.uv.y)).abs() * (*tw * *th) as f32 / area.abs();
    let level = (spread.sqrt().max(1.0).log2().floor()) as usize;
    let x0 = (p.0.min(q.0).min(r.0).floor().max(0.0) as usize).max(clip[0]);
    let x1 = (p.0.max(q.0).max(r.0).ceil().max(0.0) as usize).min(clip[2]);
    let y0 = (p.1.min(q.1).min(r.1).floor().max(0.0) as usize).max(clip[1]);
    let y1 = (p.1.max(q.1).max(r.1).ceil().max(0.0) as usize).min(clip[3]);
    let colors = [a, b, c].map(|v| v.color.to_array().map(|c| f32::from(c) / 255.0));
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            let w = [edge(q, r, at) / area, edge(r, p, at) / area, edge(p, q, at) / area];
            // A hair of give, so shared edges leave no seam.
            if w.iter().any(|&w| w < -1e-5) {
                continue;
            }
            let u = w[0] * a.uv.x + w[1] * b.uv.x + w[2] * c.uv.x;
            let v = w[0] * a.uv.y + w[1] * b.uv.y + w[2] * c.uv.y;
            let texel = texture.at(level, u, v);
            let source: [f32; 4] = std::array::from_fn(|i| texel[i] * (w[0] * colors[0][i] + w[1] * colors[1][i] + w[2] * colors[2][i]));
            let pixel = &mut out[y * wide + x];
            *pixel = std::array::from_fn(|i| source[i] + pixel[i] * (1.0 - source[3]));
        }
    }
}

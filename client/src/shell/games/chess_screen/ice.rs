//! The board itself: a slab of ice with a rim of snow blocks, like the card
//! table's, seen from a little in front. It is laid out once for each size and
//! kept; a frame only adds it again, and writes the letters round it.

use std::sync::Arc;

use banada_ui::{self as kit, chess_art::ICE};
use eframe::egui::{self, epaint::Vertex, vec2, Align2, Color32, Id, Mesh, Painter, Pos2, Shape, Stroke, TextureId};

use super::layout::Layout;
use crate::shell::games::full_table::{ice::shadow, Places};

/// The rim's width in squares.
fn rim(at: &Layout) -> f32 {
    at.rim / (at.near / 8.0)
}

fn rgb(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

fn rgba(c: u32) -> Color32 {
    let [r, g, b, a] = c.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Four corners, each with its colour, as two triangles split from the second
/// to the fourth: a gradient from the first corner to the third.
fn shaded(corners: [Pos2; 4], colors: [Color32; 4]) -> Shape {
    let vertices = corners.into_iter().zip(colors).map(|(pos, color)| Vertex { pos, uv: egui::epaint::WHITE_UV, color }).collect();
    Shape::mesh(Mesh { indices: vec![0, 1, 3, 1, 2, 3], vertices, texture_id: TextureId::default() })
}

fn slab(at: &Layout, places: &Places) -> Vec<Shape> {
    let o = rim(at);
    let deep = at.len(at.pick(26.0, 16.0));
    let down = |p: Pos2| p + vec2(0.0, deep);
    let line = |width: f32, color: Color32| Stroke::new(at.len(width), color);
    let (a, b) = (at.at(-o, -o * 1.05), at.at(8.0 + o, -o * 1.05));
    let (c, d) = (at.at(8.0 + o, 8.0 + o * 0.85), at.at(-o, 8.0 + o * 0.85));

    // The soft shadow under it, round its outline in the drawing's units.
    let corners = [a, b, down(c), down(d)];
    let round: Vec<Pos2> = (0..4)
        .flat_map(|i| {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            (0..16).map(move |k| from.lerp(to, k as f32 / 16.0))
        })
        .map(|p| ((p - at.rect.min) / at.s).to_pos2())
        .collect();
    let mut out = vec![shadow(places, &round)];

    let (front, bottom) = (rgb(0x1a2a5c), rgb(0x0a1230));
    out.push(shaded([d, c, down(c), down(d)], [front, front, bottom, bottom]));
    out.push(Shape::closed_line(vec![d, c, down(c), down(d)], line(1.3, rgb(0x8b97c6))));
    let (far, near) = (rgb(0x0f1a40), rgb(0x1a2a5a));
    out.push(shaded([a, b, c, d], [far, far, near, near]));
    out.push(Shape::closed_line(vec![a, b, c, d], line(1.6, rgb(0xa3b0dc))));

    // The rim is cut from blocks.
    let cut = line(1.2, rgba(0x5d67_92c0));
    for i in 0..=16 {
        let t = i as f32 / 2.0;
        let lip = at.at(t, 8.0 + o * 0.85);
        out.push(Shape::line_segment([at.at(t, 8.0), lip], cut));
        out.push(Shape::line_segment([at.at(t, -o * 1.05), at.at(t, 0.0)], cut));
        out.push(Shape::line_segment([at.at(-o, t), at.at(0.0, t)], cut));
        out.push(Shape::line_segment([at.at(8.0, t), at.at(8.0 + o, t)], cut));
        if i % 2 == 1 {
            out.push(Shape::line_segment([lip, down(lip)], cut));
        }
    }

    for v in 0..8u8 {
        for u in 0..8u8 {
            let (x, y) = (f32::from(u), f32::from(v));
            let corners = [at.at(x, y), at.at(x + 1.0, y), at.at(x + 1.0, y + 1.0), at.at(x, y + 1.0)];
            let light = (u + v) % 2 == 0;
            let [first, middle, last] = ICE[usize::from(!light)];
            out.push(shaded(corners, [first, middle, last, middle]));
            out.push(Shape::closed_line(corners.to_vec(), line(1.0, if light { rgba(0xbcd6_ff66) } else { rgba(0x4a69_ad55) })));
            // A shine and a scratch here and there: ice, not paint.
            if (u32::from(u) * 5 + u32::from(v) * 3) % 4 == 0 {
                let shine = line(1.2, if light { rgba(0xe6f3_ff70) } else { rgba(0x7ff0_ff30) });
                out.push(Shape::line_segment([at.at(x + 0.2, y + 0.42), at.at(x + 0.42, y + 0.16)], shine));
                out.push(Shape::line_segment([at.at(x + 0.3, y + 0.5), at.at(x + 0.46, y + 0.28)], shine));
            }
        }
    }
    out.push(Shape::closed_line(vec![at.at(0.0, 0.0), at.at(8.0, 0.0), at.at(8.0, 8.0), at.at(0.0, 8.0)], line(1.8, rgba(0x7ff0_ffa0))));
    out
}

/// Draw the board, with a to h in front of it and 1 to 8 up its left side.
pub fn paint(painter: &Painter, at: &Layout, places: &Places) {
    let id = Id::unique("chess-ice");
    let kept = painter.ctx().data(|d| d.get_temp::<Arc<(Layout, Vec<Shape>)>>(id));
    // Which side is at the bottom makes no difference to the ice.
    let same = Layout { flip: false, ..*at };
    let kept = kept.filter(|k| k.0 == same).unwrap_or_else(|| {
        let built = Arc::new((same, slab(&same, places)));
        painter.ctx().data_mut(|d| d.insert_temp(id, built.clone()));
        built
    });
    painter.extend(kept.1.iter().cloned());

    let o = rim(at);
    let font = kit::mono(at.label(at.pick(15.0, 12.0)));
    let ink = rgb(0xaebbe4);
    for i in 0..8u8 {
        let n = f32::from(i) + 0.5;
        let (file, rank) = if at.flip { (7 - i, i + 1) } else { (i, 8 - i) };
        painter.text(at.at(n, 8.0 + o * 0.42), Align2::CENTER_CENTER, char::from(b'a' + file), font.clone(), ink);
        painter.text(at.at(-o * 0.52, n + 0.05), Align2::CENTER_CENTER, rank, font.clone(), ink);
    }
}

//! What never moves: the igloo round it, the night in the arch and the wall of
//! ice. Tessellated once for a window's size; in a dark room the same mesh is
//! only dimmed.

use std::{f32::consts::PI, sync::Arc};

use eframe::egui::{
    self,
    epaint::{Mesh, TessellationOptions, Tessellator},
    pos2, vec2, Color32, Pos2, Rect, Shape, Stroke,
};

use super::{brush::{faded, hex, rounded, BG, CYAN}, layout::Layout};

#[derive(Default)]
pub struct Back {
    plain: Option<(Layout, Arc<Mesh>)>,
    dimmed: Option<(u8, Arc<Mesh>)>,
}

impl Back {
    /// `dark`: fiftieths of the way to black, out of 50.
    pub fn paint(&mut self, painter: &egui::Painter, lay: &Layout, dark: u8) {
        if self.plain.as_ref().is_none_or(|p| p.0 != *lay) {
            let mut mesh = Mesh::default();
            let mut tessellator = Tessellator::new(painter.ctx().pixels_per_point(), TessellationOptions::default(), [1, 1], Vec::new());
            for shape in shapes(lay) {
                tessellator.tessellate_shape(shape, &mut mesh);
            }
            (self.plain, self.dimmed) = (Some((*lay, Arc::new(mesh))), None);
        }
        let Some((_, plain)) = &self.plain else { return };
        let mesh = if dark == 0 {
            plain.clone()
        } else {
            if self.dimmed.as_ref().is_none_or(|d| d.0 != dark) {
                let k = 1.0 - 0.97 * f32::from(dark) / 50.0;
                let mut mesh = (**plain).clone();
                mesh.vertices.iter_mut().for_each(|v| v.color = v.color.gamma_multiply(k));
                self.dimmed = Some((dark, Arc::new(mesh)));
            }
            self.dimmed.as_ref().map_or_else(|| plain.clone(), |d| d.1.clone())
        };
        painter.rect_filled(Rect::from_min_size(lay.origin, vec2(lay.w, lay.h) * lay.u), 0, Color32::BLACK);
        painter.add(Shape::Mesh(mesh));
    }
}

/// A shape filled from `middle` out in rings, each point coloured by where it
/// is (in units).
fn shaded(lay: &Layout, outline: &[Pos2], middle: Pos2, rings: u32, color: impl Fn(Pos2) -> Color32) -> Shape {
    let n = outline.len() as u32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(lay.at(middle.x, middle.y), color(middle));
    for ring in 1..=rings {
        let f = ring as f32 / rings as f32;
        for p in outline {
            let at = middle + (*p - middle) * f;
            mesh.colored_vertex(lay.at(at.x, at.y), color(at));
        }
        for i in 0..n {
            let (a, b) = (1 + (ring - 1) * n + i, 1 + (ring - 1) * n + (i + 1) % n);
            if ring == 1 {
                mesh.add_triangle(0, a, b);
            } else {
                mesh.add_triangle(a - n, a, b - n);
                mesh.add_triangle(b - n, a, b);
            }
        }
    }
    Shape::mesh(mesh)
}

/// How far along a canvas's radial gradient `p` is: from a circle of `r0` round
/// `c0` to one of `r1` round `c1`.
fn radial(p: Pos2, c0: Pos2, r0: f32, c1: Pos2, r1: f32) -> f32 {
    let (d, dr, q) = (c1 - c0, r1 - r0, p - c0);
    let a = d.length_sq() - dr * dr;
    let b = -2.0 * (q.dot(d) + r0 * dr);
    let c = q.length_sq() - r0 * r0;
    let t = (-b - (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a);
    t.clamp(0.0, 1.0)
}

fn shapes(lay: &Layout) -> Vec<Shape> {
    let (cx, half, top, bottom) = (lay.cx, lay.half, lay.top, lay.bottom);
    let at = |x: f32, y: f32| lay.at(x, y);
    let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    let points = |line: Vec<Pos2>| line.into_iter().map(|p| lay.at(p.x, p.y)).collect::<Vec<_>>();
    let stroke = |w: f32, c: Color32| Stroke::new(lay.len(w), c);
    let mut out = vec![Shape::rect_filled(lay.rect(rect(0.0, 0.0, lay.w, lay.h)), 0, BG)];
    // The igloo round it: faint courses of blocks.
    let faint = Color32::from_rgba_unmultiplied(0x7f, 0xa0, 0xff, 0x12);
    for k in 0..9 {
        let r = 330.0 + k as f32 * 130.0;
        let c = pos2(cx, top + 60.0);
        let on = |a: f32, r: f32| c + vec2(a.cos() * r, a.sin() * r);
        out.push(Shape::line(points((0..=96).map(|i| on(PI + i as f32 / 96.0 * PI, r)).collect()), stroke(1.5, faint)));
        let n = 9 + k * 3;
        for j in 0..=n {
            let a = PI + (j as f32 + (k % 2) as f32 / 2.0) * PI / n as f32;
            if a > 2.0 * PI {
                break;
            }
            out.push(Shape::line_segment([at(on(a, r).x, on(a, r).y), at(on(a, r + 130.0).x, on(a, r + 130.0).y)], stroke(1.5, faint)));
        }
    }
    // The night in the arch.
    let dome: Vec<Pos2> = (0..=64).map(|i| {
        let a = PI + i as f32 / 64.0 * PI;
        pos2(cx + a.cos() * 158.0, top + a.sin() * 166.0)
    }).collect();
    out.push(shaded(lay, &dome, pos2(cx, top - 70.0), 6, |p| hex(0x0a1130).lerp_to_gamma(hex(0x14505c), ((p.y - (top - 170.0)) / 170.0).clamp(0.0, 1.0))));
    for i in 0..26u32 {
        let star = rect(cx - 150.0 + (i * 97 % 300) as f32, top - 160.0 + (i * 53 % 110) as f32, 1.6, 1.6);
        let inside = ((star.center().x - cx) / 158.0).powi(2) + ((star.center().y - top) / 166.0).powi(2) < 1.0;
        if inside {
            out.push(Shape::rect_filled(lay.rect(star), 0, Color32::from_white_alpha(0x90)));
        }
    }
    // The board: a wall of ice with a rim.
    let outer = rounded(rect(cx - half, top, half * 2.0, bottom - top), [44.0; 4]);
    out.push(Shape::convex_polygon(points(outer), hex(0x132048), stroke(2.0, hex(0x8b97c6))));
    let mut x = cx - half + 90.0;
    while x < cx + half - 60.0 {
        out.push(Shape::line_segment([at(x, bottom - 13.0), at(x, bottom - 1.0)], stroke(1.5, faded(0x8b97c6, 0.22))));
        x += 100.0;
    }
    let inner = rounded(rect(cx - half + 14.0, top + 14.0, half * 2.0 - 28.0, bottom - top - 28.0), [32.0; 4]);
    let middle = pos2(cx, (top + bottom) / 2.0);
    let deep = half.max(620.0);
    out.push(shaded(lay, &inner, middle, 14, |p| {
        let t = radial(p, pos2(cx, top + 260.0), 60.0, pos2(cx, top + 300.0), deep);
        if t < 0.6 {
            hex(0x12306a).lerp_to_gamma(hex(0x0c1b43), t / 0.6)
        } else {
            hex(0x0c1b43).lerp_to_gamma(hex(0x091231), (t - 0.6) / 0.4)
        }
    }));
    out.push(Shape::closed_line(points(inner), stroke(2.0, faded(CYAN, 0.5))));
    // The mouth the shells come out of.
    let mouth = rounded(rect(cx - 62.0, top - 3.0, 124.0, 32.0), [0.0, 0.0, 16.0, 16.0]);
    out.push(Shape::convex_polygon(points(mouth), hex(0x050817), stroke(2.0, hex(CYAN))));
    out
}

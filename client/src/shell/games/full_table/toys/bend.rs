//! Bend a card's corner: drag it and it curls after the pointer, let go and it
//! snaps flat. It shows nothing the card does not: his hidden card's underside
//! is plain ice.

use eframe::egui::{epaint::Vertex, layers::ShapeIdx, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::shell::games::full_table::{draw, ink, Places};

/// The pointer has to go this far (points) for it to be a drag and not a click.
const MOVED: f32 = 6.0;
const SNAP: f64 = 0.24;
const CLICK_SNAP: f64 = 0.38;

pub struct Grip {
    /// The card, by where it lies (units).
    pub rest: Rect,
    /// Which corner, each 0 or 1, and where the pointer took it (points).
    corner: Vec2,
    from: Pos2,
    /// How far the corner is pulled, in shares of the card's width.
    pull: Vec2,
    pub moved: bool,
    loose: Option<(f64, Vec2)>,
    pub face_down: bool,
}

impl Grip {
    /// A press at `p` on the card at `rest`, which is `area` on the screen.
    pub fn new(rest: Rect, area: Rect, p: Pos2, face_down: bool) -> Grip {
        let corner = vec2(f32::from(u8::from(p.x >= area.center().x)), f32::from(u8::from(p.y >= area.center().y)));
        Grip { rest, corner, from: p, pull: inward(corner) * 0.16, moved: false, loose: None, face_down }
    }

    /// The pointer is at `p`, over a card `w` points wide: only ever into the
    /// card, and a corner only, never the whole card.
    pub fn drag(&mut self, p: Pos2, w: f32) {
        if self.loose.is_some() {
            return;
        }
        let i = inward(self.corner);
        let raw = (p - self.from) / w + i * 0.16;
        let mut pull = vec2(i.x * (raw.x * i.x).max(0.0), i.y * (raw.y * i.y).max(0.0));
        if pull.length() > 0.85 {
            pull *= 0.85 / pull.length();
        }
        self.moved |= p.distance(self.from) > MOVED;
        self.pull = pull;
    }

    pub fn let_go(&mut self, now: f64) {
        if self.loose.is_none() {
            self.loose = Some((now, self.pull));
        }
    }

    /// Move it on. False once it lies flat again.
    pub fn step(&mut self, now: f64) -> bool {
        let Some((since, from)) = self.loose else { return true };
        let t = ((now - since) / if self.moved { SNAP } else { CLICK_SNAP }) as f32;
        if t >= 1.0 {
            return false;
        }
        // A quick click lifts the corner a little further before it snaps.
        let k = if self.moved {
            (1.0 - t).powi(2)
        } else if t < 0.4 {
            1.0 + t * 2.2
        } else {
            1.88 * ((1.0 - t) / 0.6).powi(2)
        };
        self.pull = from * k;
        true
    }

    /// Fold what was painted for this card since `from`: the corner is cut off
    /// and its underside laid back over the card.
    pub fn fold(&self, painter: &Painter, places: &Places, from: ShapeIdx) {
        let area = places.area(self.rest);
        let pull = self.pull * area.width();
        let len = pull.length();
        if len < 1.0 {
            return;
        }
        let corner = area.min + vec2(self.corner.x * area.width(), self.corner.y * area.height());
        let tip = corner + pull;
        let mid = corner + pull / 2.0;
        // The side that stays is where `a . p <= b`.
        let a = -pull / len;
        let b = a.dot(mid.to_vec2());

        let layer = painter.layer_id();
        let to = painter.ctx().graphics(|g| g.get(layer).map_or(from, |list| list.next_idx()));
        let mut shapes = Vec::new();
        painter.ctx().graphics_mut(|g| {
            for i in from.0..to.0 {
                g.entry(layer).mutate_shape(ShapeIdx(i), |s| shapes.push(std::mem::replace(&mut s.shape, Shape::Noop)));
            }
        });
        let kept: Vec<Shape> = draw::tessellate(painter, shapes).into_iter().map(|m| Shape::mesh(cut(&m, a, b))).collect();
        painter.ctx().graphics_mut(|g| g.entry(layer).mutate_shape(from, |s| s.shape = Shape::Vec(kept)));

        let gone = clip(&[area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom()], -a, -b);
        let flap: Vec<Pos2> = gone.iter().map(|&p| p - a * (2.0 * (a.dot(p.to_vec2()) - b))).collect();
        if flap.len() < 3 {
            return;
        }
        // Underside: your face-up cards show the violet back, his face down one
        // plain ice.
        let (near, far, edge) = if self.face_down {
            (Color32::from_rgb(0xf4, 0xf7, 0xff), Color32::from_rgb(0xc9, 0xd4, 0xf5), Color32::from_rgb(0x88, 0x93, 0xbf))
        } else {
            (Color32::from_rgb(0x2c, 0x2a, 0x68), Color32::from_rgb(0x0d, 0x10, 0x34), ink::VIOLET)
        };
        let fold = Color32::from_rgb(0x02, 0x06, 0x15);
        let reach = mid.distance(tip).max(1.0);
        let mut mesh = Mesh::default();
        for &p in &flap {
            let t = ((p - mid).dot(-a).abs() / reach).clamp(0.0, 1.0);
            let color = if t < 0.22 { fold.lerp_to_gamma(near, t / 0.22) } else { near.lerp_to_gamma(far, (t - 0.22) / 0.78) };
            mesh.colored_vertex(p, color);
        }
        for i in 1..flap.len() as u32 - 1 {
            mesh.add_triangle(0, i, i + 1);
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::closed_line(flap, Stroke::new(places.len(1.5).max(1.0), edge)));
    }
}

/// From a corner into the card.
fn inward(corner: Vec2) -> Vec2 {
    vec2(if corner.x > 0.5 { -1.0 } else { 1.0 }, if corner.y > 0.5 { -1.0 } else { 1.0 })
}

/// The part of a polygon where `a . p <= b`.
fn clip(poly: &[Pos2], a: Vec2, b: f32) -> Vec<Pos2> {
    let side = |p: Pos2| a.dot(p.to_vec2()) - b;
    let mut out = Vec::new();
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (fp, fq) = (side(p), side(q));
        if fp <= 0.0 {
            out.push(p);
        }
        if fp * fq < 0.0 {
            out.push(p + (q - p) * (fp / (fp - fq)));
        }
    }
    out
}

/// A mesh with everything beyond the fold taken off.
fn cut(mesh: &Mesh, a: Vec2, b: f32) -> Mesh {
    let mut out = Mesh::with_texture(mesh.texture_id);
    let side = |v: &Vertex| a.dot(v.pos.to_vec2()) - b;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
        let mut kept: Vec<Vertex> = Vec::with_capacity(4);
        for i in 0..3 {
            let (p, q) = (corners[i], corners[(i + 1) % 3]);
            let (fp, fq) = (side(&p), side(&q));
            if fp <= 0.0 {
                kept.push(p);
            }
            if fp * fq < 0.0 {
                let t = fp / (fp - fq);
                kept.push(Vertex {
                    pos: p.pos + (q.pos - p.pos) * t,
                    uv: pos2(p.uv.x + (q.uv.x - p.uv.x) * t, p.uv.y + (q.uv.y - p.uv.y) * t),
                    color: p.color.lerp_to_gamma(q.color, t),
                });
            }
        }
        let first = out.vertices.len() as u32;
        out.vertices.extend_from_slice(&kept);
        for i in 1..kept.len().saturating_sub(1) as u32 {
            out.add_triangle(first, first + i, first + i + 1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_bends_and_snaps_back() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 140.0));
        let mut g = Grip::new(area, area, pos2(90.0, 130.0), false);
        g.drag(pos2(-500.0, -500.0), 100.0);
        assert!(g.moved && (g.pull.length() - 0.85).abs() < 1e-4, "{:?}", g.pull);
        g.drag(pos2(500.0, 500.0), 100.0);
        assert_eq!(g.pull, Vec2::ZERO, "never out of the card");
        g.let_go(1.0);
        assert!(g.step(1.1));
        assert!(!g.step(2.0));
        let square = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
        assert_eq!(clip(&square, vec2(1.0, 0.0), 4.0).iter().map(|p| p.x).fold(0.0, f32::max), 4.0);
    }
}

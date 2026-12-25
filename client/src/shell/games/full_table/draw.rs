//! Drawing helpers the pieces share: shapes that move, turn, squash, fade or
//! darken as one (`Xf`), the drawing's SVG paths as points, and its curves of
//! time.

use std::sync::Arc;

use eframe::egui::{epaint::ClippedShape, epaint::Primitive, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// Banada's night colours as the drawing has them: the table is a night scene
/// in every look.
pub(in crate::shell::games) mod ink {
    use eframe::egui::Color32;

    pub const GROUND: Color32 = Color32::from_rgb(0x07, 0x0b, 0x1f);
    pub const CYAN: Color32 = Color32::from_rgb(0x7f, 0xf0, 0xff);
    pub const CORAL: Color32 = Color32::from_rgb(0xff, 0x8a, 0x7a);
    pub const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xc2);
    pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb3, 0x6b);
    /// The table's electric purple, and the white-hot middle of a neon tube of it.
    pub const NEON: Color32 = Color32::from_rgb(0xc4, 0x6b, 0xff);
    pub const NEON_CORE: Color32 = Color32::from_rgb(0xff, 0xfd, 0xf6);
    pub const VIOLET: Color32 = Color32::from_rgb(0xb4, 0x9c, 0xff);
    /// Thomas's neon purple: the plus for another hand, and the other signs.
    pub const NEON: Color32 = Color32::from_rgb(0xc4, 0x6b, 0xff);
    pub const NEON_CORE: Color32 = Color32::from_rgb(0xff, 0xfd, 0xf6);
    pub const LINE: Color32 = Color32::from_rgb(0x5d, 0x67, 0x92);
    pub const WARM: Color32 = Color32::from_rgb(0xff, 0xf3, 0xe0);
    pub const TEXT: Color32 = Color32::from_rgb(0xdf, 0xe8, 0xff);
    pub const BODY: Color32 = Color32::from_rgb(0xb6, 0xc0, 0xea);
    pub const MUTED: Color32 = Color32::from_rgb(0x8a, 0x96, 0xc8);
}

/// `#rrggbbaa`, as CSS writes it.
pub(super) fn rgba(c: u32) -> Color32 {
    let [r, g, b, a] = c.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// `#rrggbb`.
pub(super) fn rgb(c: u32) -> Color32 {
    rgba(c << 8 | 0xff)
}

/// Between two colours.
pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// How shapes are moved: scaled, then turned, about `about`, then shifted, as
/// CSS does `translate() rotate() scale()`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Xf {
    pub about: Pos2,
    pub scale: Vec2,
    /// Radians, clockwise.
    pub angle: f32,
    pub shift: Vec2,
    pub alpha: f32,
    /// 1: as it is; 0.5: half as bright (a hand that isn't in play).
    pub light: f32,
    /// Turned about the upright through `about` (CSS `rotateY`), radians, seen
    /// from `depth` points away; no depth, no turn.
    pub tilt: f32,
    pub depth: f32,
}

impl Default for Xf {
    fn default() -> Self {
        Xf { about: Pos2::ZERO, scale: Vec2::splat(1.0), angle: 0.0, shift: Vec2::ZERO, alpha: 1.0, light: 1.0, tilt: 0.0, depth: 0.0 }
    }
}

impl Xf {
    pub fn about(about: Pos2) -> Xf {
        Xf { about, ..Xf::default() }
    }

    fn still(&self) -> bool {
        Xf { about: Pos2::ZERO, ..*self } == Xf::default()
    }

    pub fn point(&self, p: Pos2) -> Pos2 {
        let mut v = p - self.about;
        // Turned about its upright, the near side comes out larger.
        let mut near = 1.0;
        if self.depth > 0.0 {
            let (s, c) = self.tilt.sin_cos();
            near = self.depth / (self.depth + v.x * s);
            v.x *= c;
        }
        let v = v * self.scale;
        let (s, c) = self.angle.sin_cos();
        self.about + (self.shift + vec2(v.x * c - v.y * s, v.x * s + v.y * c)) * near
    }

    fn color(&self, c: Color32) -> Color32 {
        let [r, g, b, a] = c.to_array();
        let d = |v: u8, k: f32| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
        let k = self.light * self.alpha;
        Color32::from_rgba_premultiplied(d(r, k), d(g, k), d(b, k), d(a, self.alpha))
    }
}

/// Shapes as one mesh each, ready to be moved or kept.
pub(super) fn tessellate(painter: &Painter, shapes: Vec<Shape>) -> Vec<eframe::egui::Mesh> {
    let clipped = shapes.into_iter().map(|shape| ClippedShape::new(Rect::EVERYTHING, shape)).collect();
    painter
        .ctx()
        .tessellate(clipped, painter.ctx().pixels_per_point())
        .into_iter()
        .filter_map(|p| match p.primitive {
            Primitive::Mesh(mesh) => Some(mesh),
            Primitive::Callback(_) => None,
        })
        .collect()
}

/// Paint `shapes`, moved as `xf` says.
pub(super) fn paint(painter: &Painter, shapes: Vec<Shape>, xf: Xf) {
    if xf.still() {
        painter.extend(shapes);
        return;
    }
    if xf.alpha <= 0.0 {
        return;
    }
    for mut mesh in tessellate(painter, shapes) {
        for v in &mut mesh.vertices {
            v.pos = xf.point(v.pos);
            v.color = xf.color(v.color);
        }
        painter.add(Shape::Mesh(Arc::new(mesh)));
    }
}

/// A textured quad (a sprite) cut into strips, so that a turn in depth bends
/// its picture evenly, then every point moved as `xf` says.
pub(super) fn bend(mesh: &mut eframe::egui::Mesh, xf: Xf) {
    const STRIPS: u32 = 12;
    if mesh.vertices.len() == 4 {
        let quad = mesh.vertices.clone();
        let corner = |right: bool, low: bool| {
            let (mut x, mut y) = (quad.iter().map(|v| v.uv.x).collect::<Vec<_>>(), quad.iter().map(|v| v.uv.y).collect::<Vec<_>>());
            x.sort_by(f32::total_cmp);
            y.sort_by(f32::total_cmp);
            let uv = pos2(x[if right { 3 } else { 0 }], y[if low { 3 } else { 0 }]);
            quad.iter().copied().min_by(|a, b| a.uv.distance(uv).total_cmp(&b.uv.distance(uv))).unwrap_or(quad[0])
        };
        let ends = [(corner(false, false), corner(true, false)), (corner(false, true), corner(true, true))];
        mesh.vertices.clear();
        mesh.indices.clear();
        for i in 0..=STRIPS {
            let t = i as f32 / STRIPS as f32;
            for (a, b) in ends {
                let mut v = a;
                (v.pos, v.uv) = (a.pos.lerp(b.pos, t), a.uv.lerp(b.uv, t));
                mesh.vertices.push(v);
            }
            if i < STRIPS {
                let a = 2 * i;
                mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
            }
        }
    }
    for v in &mut mesh.vertices {
        v.pos = xf.point(v.pos);
    }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at time `t` of 0 to 1.
pub(super) fn bezier([x1, y1, x2, y2]: [f32; 4], t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let at = |a: f32, b: f32, u: f32| 3.0 * a * u * (1.0 - u) * (1.0 - u) + 3.0 * b * u * u * (1.0 - u) + u * u * u;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let u = (lo + hi) / 2.0;
        if at(x1, x2, u) < t { lo = u } else { hi = u }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// The drawing's usual curve.
pub(super) const SOFT: [f32; 4] = [0.3, 0.7, 0.3, 1.0];
pub(super) const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
pub(super) const EASE_IN: [f32; 4] = [0.42, 0.0, 1.0, 1.0];
pub(super) const EASE_OUT: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
pub(super) const EASE_IN_OUT: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

/// Points round an ellipse, `from` to `to` radians (clockwise from the right).
pub(super) fn arc(c: Pos2, rx: f32, ry: f32, from: f32, to: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps).map(|i| {
        let a = from + (to - from) * i as f32 / steps as f32;
        c + vec2(rx * a.cos(), ry * a.sin())
    }).collect()
}

pub(super) fn ellipse(c: Pos2, rx: f32, ry: f32) -> Vec<Pos2> {
    let steps = ((rx.max(ry)).sqrt() * 9.0).clamp(20.0, 120.0) as usize;
    let mut points = arc(c, rx, ry, 0.0, std::f32::consts::TAU, steps);
    points.pop();
    points
}

pub(super) fn filled(points: Vec<Pos2>, color: Color32) -> Shape {
    Shape::convex_polygon(points, color, Stroke::NONE)
}

pub(super) fn closed(points: Vec<Pos2>, width: f32, color: Color32) -> Shape {
    Shape::closed_line(points, Stroke::new(width, color))
}

/// Dashes `dash` long and `gap` apart round a closed line.
pub(super) fn dashed(points: &[Pos2], dash: f32, gap: f32, width: f32, color: Color32) -> Vec<Shape> {
    let mut round = points.to_vec();
    round.extend(points.first().copied());
    Shape::dashed_line(&round, Stroke::new(width, color), dash, gap)
}

/// The lines of an SVG path as points. Knows `M L H V Q C Z`, absolute, each
/// letter followed by its numbers: the drawing's suits and card back.
pub(super) fn path(d: &str, to: impl Fn(f32, f32) -> Pos2) -> Vec<Vec<Pos2>> {
    let mut parts: Vec<(char, Vec<f32>)> = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, parts: &mut Vec<(char, Vec<f32>)>| {
        if let (Ok(n), Some(last)) = (number.parse(), parts.last_mut()) {
            last.1.push(n);
        }
        number.clear();
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            flush(&mut number, &mut parts);
            parts.push((c, Vec::new()));
        } else if c == ' ' || c == ',' {
            flush(&mut number, &mut parts);
        } else {
            number.push(c);
        }
    }
    flush(&mut number, &mut parts);
    let mut lines: Vec<Vec<Pos2>> = Vec::new();
    let mut line: Vec<Pos2> = Vec::new();
    let mut at = pos2(0.0, 0.0);
    let mut start = at;
    let go = |line: &mut Vec<Pos2>, p: Pos2| line.push(to(p.x, p.y));
    for (letter, n) in parts {
        match letter {
            'M' => {
                if line.len() > 1 {
                    lines.push(std::mem::take(&mut line));
                }
                line.clear();
                at = pos2(n[0], n[1]);
                start = at;
                go(&mut line, at);
                for p in n[2..].as_chunks::<2>().0 {
                    at = pos2(p[0], p[1]);
                    go(&mut line, at);
                }
            }
            'L' => {
                for p in n.as_chunks::<2>().0 {
                    at = pos2(p[0], p[1]);
                    go(&mut line, at);
                }
            }
            'H' => {
                at.x = n[0];
                go(&mut line, at);
            }
            'V' => {
                at.y = n[0];
                go(&mut line, at);
            }
            'Q' => {
                for q in n.as_chunks::<4>().0 {
                    let (from, mid, end) = (at, pos2(q[0], q[1]), pos2(q[2], q[3]));
                    for i in 1..=10 {
                        let t = i as f32 / 10.0;
                        go(&mut line, from.lerp(mid, t).lerp(mid.lerp(end, t), t));
                    }
                    at = end;
                }
            }
            'C' => {
                for q in n.as_chunks::<6>().0 {
                    let (from, a, b, end) = (at, pos2(q[0], q[1]), pos2(q[2], q[3]), pos2(q[4], q[5]));
                    for i in 1..=14 {
                        let t = i as f32 / 14.0;
                        let (p, q, r) = (from.lerp(a, t), a.lerp(b, t), b.lerp(end, t));
                        go(&mut line, p.lerp(q, t).lerp(q.lerp(r, t), t));
                    }
                    at = end;
                }
            }
            'Z' => {
                at = start;
                go(&mut line, at);
            }
            _ => {}
        }
    }
    if line.len() > 1 {
        lines.push(line);
    }
    lines
}

/// Lines with round ends and joints.
pub(super) fn round_lines(lines: Vec<Vec<Pos2>>, width: f32, color: Color32) -> Vec<Shape> {
    let mut shapes = Vec::new();
    for line in lines {
        let ends = [line[0], line[line.len() - 1]];
        if ends[0].distance(ends[1]) > 0.01 {
            shapes.extend(ends.map(|p| filled(ellipse(p, width / 2.0, width / 2.0), color)));
        }
        shapes.push(Shape::line(line, Stroke::new(width, color)));
    }
    shapes
}

//! Drawing in the board's units, with the page's own colours.

use banada_ui as kit;
use eframe::egui::{epaint::Mesh, pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

use super::layout::Layout;

pub const CAP: Color32 = Color32::from_rgb(0x0a, 0x11, 0x30);
pub const BG: Color32 = Color32::from_rgb(0x07, 0x0b, 0x1f);
pub const LINE: u32 = 0x5d6792;
pub const MUTED: u32 = 0x8a96c8;
pub const BODY: u32 = 0xb6c0ea;
pub const TEXT: u32 = 0xdfe8ff;
pub const CYAN: u32 = 0x7ff0ff;
pub const CORAL: u32 = 0xff8a7a;
pub const MINT: u32 = 0x5ef2c2;
pub const VIOLET: u32 = 0xb49cff;
pub const PINK: u32 = 0xff7fb8;
pub const AMBER: u32 = 0xffb36b;

pub const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// `color` at `alpha`, as a canvas's globalAlpha has it.
pub fn faded(color: u32, alpha: f32) -> Color32 {
    hex(color).gamma_multiply(alpha.clamp(0.0, 1.0))
}

/// Light added to what is under it.
pub fn added(color: u32, alpha: f32) -> Color32 {
    let c = faded(color, alpha);
    Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0)
}

pub fn mix(from: u32, to: u32, by: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |all, at| {
        let (a, b) = (((from >> at) & 255) as f32, ((to >> at) & 255) as f32);
        all | (((a + (b - a) * by).round() as u32) << at)
    })
}

/// A rounded box's outline, clockwise, with its own radius at each corner
/// (top left, top right, bottom right, bottom left).
pub fn rounded(rect: Rect, radius: [f32; 4]) -> Vec<Pos2> {
    const STEPS: usize = 7;
    let corners = [
        (rect.left_top() + vec2(radius[0], radius[0]), radius[0], 180.0),
        (rect.right_top() + vec2(-radius[1], radius[1]), radius[1], 270.0),
        (rect.right_bottom() - vec2(radius[2], radius[2]), radius[2], 0.0),
        (rect.left_bottom() + vec2(radius[3], -radius[3]), radius[3], 90.0),
    ];
    let mut out = Vec::new();
    for (c, r, from) in corners {
        if r <= 0.0 {
            out.push(c);
            continue;
        }
        out.extend((0..=STEPS).map(|i| c + r * eframe::egui::Vec2::angled((from + 90.0 * i as f32 / STEPS as f32).to_radians())));
    }
    out
}

/// A soft light: `ink` at the middle, gone at the edge of the oval in `rect`.
pub fn glow(rect: Rect, ink: u32, alpha: f32) -> Shape {
    const SIDES: u32 = 24;
    let mut mesh = Mesh::default();
    let (c, half) = (rect.center(), rect.size() / 2.0);
    mesh.colored_vertex(c, faded(ink, alpha * 0.69));
    for (out, a) in [(0.35, 0.282), (1.0, 0.0)] {
        for i in 0..SIDES {
            let (s, co) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(c + vec2(co * half.x, s * half.y) * out, faded(ink, alpha * a));
        }
    }
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 1 + SIDES + i, 1 + SIDES + j);
        mesh.add_triangle(1 + i, 1 + SIDES + j, 1 + j);
    }
    Shape::mesh(mesh)
}

/// A painter that is told everything in units.
pub struct Brush<'a> {
    pub painter: &'a Painter,
    pub lay: Layout,
}

impl Brush<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.lay.at(x, y)
    }

    pub fn len(&self, units: f32) -> f32 {
        self.lay.len(units)
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.lay.u)
    }

    pub fn add(&self, shape: impl Into<Shape>) {
        self.painter.add(shape);
    }

    fn corner(&self, r: f32) -> CornerRadius {
        CornerRadius::same(self.len(r).round().clamp(0.0, 255.0) as u8)
    }

    pub fn fill(&self, rect: Rect, r: f32, color: Color32) {
        self.painter.rect_filled(rect, self.corner(r), color);
    }

    /// A line round `rect`, half inside and half out, as a canvas strokes.
    pub fn frame(&self, rect: Rect, r: f32, width: f32, color: Color32) {
        self.painter.rect_stroke(rect, self.corner(r), Stroke::new(self.len(width), color), StrokeKind::Middle);
    }

    pub fn poly(&self, points: Vec<Pos2>, fill: Color32, width: f32, line: Color32) {
        self.add(Shape::convex_polygon(points, fill, Stroke::new(self.len(width), line)));
    }

    pub fn glow(&self, x: f32, y: f32, w: f32, h: f32, ink: u32, alpha: f32) {
        self.add(glow(self.rect(x, y, w, h), ink, alpha));
    }

    /// Words with their middle at `x`, `y`. `size` in units; never too small
    /// to read.
    pub fn words(&self, x: f32, y: f32, words: &str, font: fn(f32) -> FontId, size: f32, color: Color32) -> Rect {
        self.painter.text(self.at(x, y), Align2::CENTER_CENTER, words, font(self.font(size)), color)
    }

    /// `size` units as a font's size: in quarter points, so that a size that
    /// breathes makes few of them.
    pub fn font(&self, size: f32) -> f32 {
        font_size(&self.lay, size)
    }
}

pub fn font_size(lay: &Layout, units: f32) -> f32 {
    (lay.len(units).max(9.2) * 4.0).round() / 4.0
}

pub fn mono(size: f32) -> FontId {
    kit::mono_bold(size)
}

/// `p` turned by `angle` round `c`.
pub fn turned(p: Pos2, c: Pos2, angle: f32) -> Pos2 {
    let (s, co) = angle.sin_cos();
    let d = p - c;
    c + vec2(d.x * co - d.y * s, d.x * s + d.y * co)
}

/// A shape `angle` round `c` and `up` points higher, for a chip that hops.
pub fn hopped(shape: &mut Shape, c: Pos2, angle: f32, up: f32) {
    let go = |p: Pos2| {
        let p = turned(p, c, angle);
        pos2(p.x, p.y - up)
    };
    match shape {
        Shape::Vec(all) => all.iter_mut().for_each(|s| hopped(s, c, angle, up)),
        Shape::Mesh(mesh) => std::sync::Arc::make_mut(mesh).vertices.iter_mut().for_each(|v| v.pos = go(v.pos)),
        Shape::Path(path) => path.points.iter_mut().for_each(|p| *p = go(*p)),
        Shape::Text(text) => {
            text.pos = go(text.pos);
            text.angle += angle;
        }
        Shape::Circle(circle) => circle.center = go(circle.center),
        other => other.translate(vec2(0.0, -up)),
    }
}

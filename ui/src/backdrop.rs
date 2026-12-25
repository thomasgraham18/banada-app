//! Small painted places for a buddy to stand in: the pictures of its story and
//! the Snow Market's stage. Only what is behind and under it; whoever draws one
//! puts the things and the buddy on top. They are pictures: the same night in every
//! theme.

use eframe::egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};

/// Where the feet of whoever stands in a place are, as a share of its height.
pub const FEET: f32 = 0.90;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// Inside the igloo.
    Room,
    /// Snow at night, under the stars.
    Snow,
    /// Long ago, at dusk.
    Dusk,
    /// High up, over the clouds.
    Sky,
    /// The Snow Market's village: a wide one, its snow from `MARKET_GROUND` down.
    Market,
}

/// Where the snow is stood on in `Place::Market`, as a share of its height.
pub const MARKET_GROUND: f32 = 0.80;
/// The sky's colour along the top of `Place::Market`.
pub const MARKET_SKY: Color32 = rgb(0x0d1a4d);
/// Words on these places, and the lit title's colour and its glow: the night
/// is the same in every theme, so what is written on it is too.
pub const INK: Color32 = rgb(0xdfe8ff);
/// A sign's board and its two woods, as on the signpost at night.
pub const BOARD: Color32 = rgb(0x182150);
/// Its edge: it hangs in the night, whatever the theme.
pub const BOARD_EDGE: Color32 = rgb(0x5ef2c2);
pub const WOOD: (Color32, Color32) = (rgb(0xc08a62), rgb(0x8f6248));
pub const WOOD_EDGE: Color32 = rgb(0x101941);
pub const TITLE: (Color32, Color32) = (rgb(0xfff3e0), rgb(0xff6a5c));

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The place, filling `rect`; its corners are the caller's to round off
/// (`frame`).
pub fn paint(painter: &Painter, rect: Rect, place: Place) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    if place == Place::Market {
        return market(&painter, rect);
    }
    let (top, foot) = match place {
        Place::Room | Place::Snow => (rgb(0x0c1a4a), rgb(0x2b4c94)),
        Place::Dusk => (rgb(0x2a1846), rgb(0xa4623c)),
        Place::Sky => (rgb(0x0a1440), rgb(0x3c5fae)),
        Place::Market => return,
    };
    sky(&painter, rect, top, foot);
    match place {
        Place::Room => room(&painter, rect),
        Place::Snow => {
            stars(&painter, rect, 26);
            hill(&painter, rect, 0.80, 0.055, 0.0, rgb(0x6f93dc));
            hill(&painter, rect, 0.87, 0.035, 2.2, rgb(0xdbe9ff));
        }
        Place::Dusk => {
            stars(&painter, rect, 14);
            hill(&painter, rect, 0.78, 0.06, 0.8, rgb(0x5a4a7a));
            hill(&painter, rect, 0.86, 0.04, 2.6, rgb(0x8a6a4a));
        }
        Place::Sky => {
            stars(&painter, rect, 34);
            for (x, y, size) in [(0.12, 0.93, 0.34), (0.52, 0.98, 0.40), (0.88, 0.90, 0.30), (0.20, 0.30, 0.13), (0.78, 0.42, 0.12)] {
                cloud(&painter, rect, x, y, size);
            }
        }
        Place::Market => {}
    }
}

fn market(painter: &Painter, rect: Rect) {
    let horizon = rect.top() + rect.height() * 0.78;
    sky(painter, Rect::from_min_max(rect.min, pos2(rect.right(), horizon)), MARKET_SKY, rgb(0x223f86));
    painter.rect_filled(Rect::from_min_max(pos2(rect.left(), horizon), rect.max), 0.0, rgb(0x223f86));
    let unit = (rect.height() / 600.0).clamp(0.6, 1.4);
    for i in 0..46_u32 {
        let at = rect.lerp_inside(vec2((i as f32 * 0.618) % 1.0, (i as f32 * 0.377) % 0.66));
        let faint = 0.35 + (i * 7 % 6) as f32 / 10.0;
        painter.circle_filled(at, if i % 5 == 0 { 1.5 } else { 1.0 } * unit, rgb(0xdfe8ff).gamma_multiply(faint));
    }
    // Two long hills, each edge two bends: a start, and for each bend the
    // point it leans to and its end.
    bends(painter, rect, (0.0, 0.76), [((0.28, 0.60), (0.60, 0.76)), ((0.92, 0.92), (1.0, 0.80))], rgb(0x6b8fdc));
    bends(painter, rect, (0.0, 0.82), [((0.38, 0.88), (0.64, 0.84)), ((0.90, 0.80), (1.0, 0.81))], rgb(0xdbe8ff));
}

type Share = (f32, f32);

/// Everything under an edge of two bends.
fn bends(painter: &Painter, rect: Rect, start: Share, bends: [(Share, Share); 2], color: Color32) {
    const STEPS: u32 = 24;
    let mut mesh = Mesh::default();
    let mut from = start;
    let mut n = 0;
    for (lean, to) in bends {
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let along = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
            let x = along(from.0, lean.0, to.0);
            mesh.colored_vertex(rect.lerp_inside(vec2(x, along(from.1, lean.1, to.1))), color);
            mesh.colored_vertex(rect.lerp_inside(vec2(x, 1.0)), color);
            if n > 0 {
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
            n += 2;
        }
        from = to;
    }
    painter.add(Shape::mesh(mesh));
}

fn sky(painter: &Painter, rect: Rect, top: Color32, foot: Color32) {
    let mut mesh = Mesh::default();
    for (corner, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), foot), (rect.left_bottom(), foot)] {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// The same stars every time, in the upper half.
fn stars(painter: &Painter, rect: Rect, count: usize) {
    let unit = rect.height() / 380.0;
    let color = rgb(0xdfe9ff);
    for i in 0..count {
        let at = rect.min + vec2((i * 97 % 540) as f32 / 540.0 * rect.width(), (i * 53 % 210) as f32 / 380.0 * rect.height());
        let size = if i % 3 == 0 { 2.6 } else { 1.6 };
        painter.circle_filled(at, size * unit, color.gamma_multiply(0.5 + (i % 4) as f32 * 0.12));
    }
}

/// Snow from `at` (a share of the height) down, its edge a slow wave.
fn hill(painter: &Painter, rect: Rect, at: f32, wave: f32, shift: f32, color: Color32) {
    let mut mesh = Mesh::default();
    const STEPS: u32 = 32;
    for i in 0..=STEPS {
        let along = i as f32 / STEPS as f32;
        let y = at - wave * (along * 5.0 + shift).sin();
        mesh.colored_vertex(rect.lerp_inside(vec2(along, y)), color);
        mesh.colored_vertex(rect.lerp_inside(vec2(along, 1.0)), color);
        if i > 0 {
            let n = i * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn cloud(painter: &Painter, rect: Rect, x: f32, y: f32, size: f32) {
    let color = rgb(0xc6d8fb);
    let wide = rect.width() * size;
    let middle = rect.lerp_inside(vec2(x, y));
    for (across, up, radius) in [(-0.30, 0.02, 0.15), (-0.08, 0.10, 0.21), (0.18, 0.06, 0.18), (0.36, 0.0, 0.13)] {
        painter.circle_filled(middle + vec2(across, -up) * wide, radius * wide, color);
    }
}

fn room(painter: &Painter, rect: Rect) {
    let floor = 0.855;
    let at = |x: f32, y: f32| rect.lerp_inside(vec2(x, y));
    let arch = |half: f32, top: f32| -> Vec<Pos2> {
        (0..=40)
            .map(|i| {
                let turn = std::f32::consts::PI * i as f32 / 40.0;
                at(0.5 - half * turn.cos(), floor - (floor - top) * turn.sin().max(0.0).powf(0.8))
            })
            .collect()
    };
    let width = (rect.height() / 110.0).max(1.0);
    let faint = rgb(0x324a8c);
    for y in [0.34, 0.58] {
        painter.line_segment([at(0.12, y), at(0.88, y)], Stroke::new(width * 0.7, faint));
    }
    painter.add(Shape::line(arch(0.33, 0.16), Stroke::new(width * 0.7, faint)));
    painter.add(Shape::line(arch(0.47, 0.10), Stroke::new(width, rgb(0x5a78c4))));
    painter.rect_filled(Rect::from_min_max(at(0.0, floor), rect.max), 0.0, rgb(0x8fb0e8));
    let rug = vec2(rect.width() * 0.32, rect.height() * 0.045);
    painter.add(Shape::ellipse_filled(pos2(rect.center().x, at(0.0, FEET).y), rug, rgb(0xd9e8ff)));
}

/// Cuts the corners of a painted `rect` round and draws its edge. `ground` is
/// what is around it.
pub fn frame(painter: &Painter, rect: Rect, radius: f32, ground: Color32, edge: Stroke) {
    for (corner, right, down) in [(rect.left_top(), 1.0, 1.0), (rect.right_top(), -1.0, 1.0), (rect.right_bottom(), -1.0, -1.0), (rect.left_bottom(), 1.0, -1.0)] {
        let center = corner + vec2(right, down) * radius;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(corner, ground);
        for i in 0..=12_u32 {
            let turn = std::f32::consts::FRAC_PI_2 * i as f32 / 12.0;
            mesh.colored_vertex(center - vec2(right * turn.cos(), down * turn.sin()) * radius, ground);
            if i > 0 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
    painter.rect_stroke(rect, radius, edge, eframe::egui::StrokeKind::Inside);
}

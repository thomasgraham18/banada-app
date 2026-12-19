//! Low-level drawing: gradient fills, soft glows, the app's line icons and
//! text cut to a width. egui fills shapes with one colour, so gradients are
//! drawn as meshes (triangles with a colour per corner).

use eframe::egui::{
    self, epaint::Mesh, pos2, text::LayoutJob, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke,
    Vec2,
};

use crate::tokens::*;

/// Fill a rounded rectangle with a colour that varies across it:
/// `color_at(t)` gets `t` from 0 at the left edge to 1 at the right (or
/// top to bottom when `vertical`). The edge is anti-aliased by hand: a
/// ring one pixel wide fades to transparent.
pub fn gradient_rect(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    vertical: bool,
    color_at: impl Fn(f32) -> Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let pixel = 1.0 / painter.ctx().pixels_per_point();
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(pixel);
    // Points around the outline, each with its outward direction. Only the
    // corner arcs need points: the straight edges join them.
    let segments = ((radius / pixel).sqrt() * 2.0).clamp(3.0, 16.0) as usize;
    let corners = [
        (pos2(rect.right() - radius, rect.top() + radius), -90.0_f32),
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (pos2(rect.left() + radius, rect.bottom() - radius), 90.0),
        (pos2(rect.left() + radius, rect.top() + radius), 180.0),
    ];
    let mut outline: Vec<(Pos2, Vec2)> = Vec::with_capacity(4 * (segments + 1));
    for (center, start) in corners {
        for i in 0..=segments {
            let angle = (start + 90.0 * i as f32 / segments as f32).to_radians();
            let dir = vec2(angle.cos(), angle.sin());
            outline.push((center + dir * radius, dir));
        }
    }
    let t_of = |p: Pos2| {
        if vertical {
            ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0)
        } else {
            ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0)
        }
    };

    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(t_of(rect.center())));
    let n = outline.len() as u32;
    for (p, dir) in &outline {
        let inner = *p - *dir * (pixel / 2.0);
        let outer = *p + *dir * (pixel / 2.0);
        let color = color_at(t_of(*p));
        mesh.colored_vertex(inner, color);
        mesh.colored_vertex(outer, Color32::TRANSPARENT);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (inner_i, outer_i) = (1 + 2 * i, 2 + 2 * i);
        let (inner_j, outer_j) = (1 + 2 * j, 2 + 2 * j);
        mesh.add_triangle(0, inner_i, inner_j);
        mesh.add_triangle(inner_i, outer_i, inner_j);
        mesh.add_triangle(inner_j, outer_i, outer_j);
    }
    painter.add(Shape::mesh(mesh));
}

/// The brand gradient (`ACCENT` to `ACCENT_2`) at `t`, with `alpha` (0 to 1).
pub fn brand(t: f32, alpha: f32) -> Color32 {
    ACCENT.lerp_to_gamma(ACCENT_2, t).gamma_multiply(alpha)
}

/// A soft round glow that fades out to nothing at `radius`: light for the
/// window backdrop and behind highlighted things.
pub fn glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    // Rings from the centre outwards, with how much of the colour each keeps.
    const RINGS: [(f32, f32); 5] = [(0.0, 1.0), (0.25, 0.78), (0.5, 0.42), (0.75, 0.14), (1.0, 0.0)];
    const STEPS: usize = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for &(r, keep) in &RINGS[1..] {
        for s in 0..STEPS {
            let angle = std::f32::consts::TAU * s as f32 / STEPS as f32;
            mesh.colored_vertex(center + vec2(angle.cos(), angle.sin()) * radius * r, color.gamma_multiply(keep));
        }
    }
    let ring = |k: usize, s: usize| (1 + k * STEPS + s % STEPS) as u32;
    for s in 0..STEPS {
        mesh.add_triangle(0, ring(0, s), ring(0, s + 1));
    }
    for k in 0..RINGS.len() - 2 {
        for s in 0..STEPS {
            mesh.add_triangle(ring(k, s), ring(k + 1, s), ring(k, s + 1));
            mesh.add_triangle(ring(k, s + 1), ring(k + 1, s), ring(k + 1, s + 1));
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The window's backdrop behind the pages: two faint glows in the brand
/// colours, so the dark background isn't flat. Kept inside `rect`.
pub fn backdrop(painter: &Painter, rect: Rect) {
    let painter = &painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let size = rect.width().max(rect.height());
    glow(painter, pos2(rect.right() - size * 0.08, rect.top() - size * 0.10), size * 0.55, ACCENT.gamma_multiply(0.09));
    glow(painter, pos2(rect.left() + size * 0.15, rect.bottom() + size * 0.18), size * 0.5, ACCENT_2.gamma_multiply(0.05));
}

/// Text on one line, cut with "…" if it's wider than `max_width`. Placed
/// with its left edge at `pos.x`, centred on `pos.y`. Returns its rect.
pub fn text_elided(painter: &Painter, pos: Pos2, text: &str, font: FontId, color: Color32, max_width: f32) -> Rect {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(pos2(pos.x, pos.y - galley.size().y / 2.0), galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// The app's line icons, drawn rather than taken from a font so they look
/// the same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    /// Mod packs: a stack of layers.
    Layers,
    /// Minecraft: a cube.
    Cube,
    Download,
    /// Activity: a pulse line.
    Pulse,
    /// Settings: three sliders.
    Sliders,
    /// A server (the admin tool).
    Server,
    ChevronRight,
    Minimize,
    Maximize,
    /// Two overlapping windows: un-maximize.
    Restore,
    Close,
}

/// Draw `icon` to fit in `rect` (drawn on a 20 x 20 grid, then scaled).
pub fn icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width().min(rect.height()) / 20.0;
    let origin = rect.center() - vec2(10.0, 10.0) * scale;
    let p = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let stroke = Stroke::new((1.6 * scale).max(1.0), color);
    let line = |points: Vec<Pos2>| painter.add(Shape::line(points, stroke));
    let closed = |points: Vec<Pos2>| painter.add(Shape::closed_line(points, stroke));
    match icon {
        Icon::Home => {
            closed(vec![p(3.0, 9.0), p(10.0, 3.0), p(17.0, 9.0), p(17.0, 17.0), p(3.0, 17.0)]);
            line(vec![p(8.0, 17.0), p(8.0, 12.0), p(12.0, 12.0), p(12.0, 17.0)]);
        }
        Icon::Layers => {
            closed(vec![p(10.0, 3.0), p(18.0, 7.0), p(10.0, 11.0), p(2.0, 7.0)]);
            line(vec![p(2.0, 10.5), p(10.0, 14.5), p(18.0, 10.5)]);
            line(vec![p(2.0, 14.0), p(10.0, 18.0), p(18.0, 14.0)]);
        }
        Icon::Cube => {
            closed(vec![p(10.0, 2.5), p(17.0, 6.25), p(17.0, 13.75), p(10.0, 17.5), p(3.0, 13.75), p(3.0, 6.25)]);
            line(vec![p(3.0, 6.25), p(10.0, 10.0), p(17.0, 6.25)]);
            line(vec![p(10.0, 10.0), p(10.0, 17.5)]);
        }
        Icon::Download => {
            line(vec![p(10.0, 3.0), p(10.0, 13.0)]);
            line(vec![p(6.0, 9.0), p(10.0, 13.0), p(14.0, 9.0)]);
            line(vec![p(3.0, 13.5), p(3.0, 17.0), p(17.0, 17.0), p(17.0, 13.5)]);
        }
        Icon::Pulse => {
            line(vec![p(2.0, 10.0), p(6.0, 10.0), p(8.5, 4.0), p(11.5, 16.0), p(14.0, 10.0), p(18.0, 10.0)]);
        }
        Icon::Sliders => {
            for (y, knob) in [(5.0, 13.0), (10.0, 6.5), (15.0, 11.0)] {
                line(vec![p(3.0, y), p(17.0, y)]);
                painter.circle_filled(p(knob, y), 2.4 * scale, color);
            }
        }
        Icon::Server => {
            for top in [3.0, 11.0] {
                closed(vec![p(3.0, top), p(17.0, top), p(17.0, top + 6.0), p(3.0, top + 6.0)]);
                painter.circle_filled(p(6.0, top + 3.0), 1.1 * scale, color);
            }
        }
        Icon::ChevronRight => {
            line(vec![p(8.0, 5.0), p(13.0, 10.0), p(8.0, 15.0)]);
        }
        // The window buttons use thinner, Windows-like lines.
        Icon::Minimize => {
            let thin = Stroke::new(scale.max(1.0), color);
            painter.line_segment([p(5.0, 10.0), p(15.0, 10.0)], thin);
        }
        Icon::Maximize => {
            let thin = Stroke::new(scale.max(1.0), color);
            painter.rect_stroke(Rect::from_min_max(p(5.0, 5.0), p(15.0, 15.0)), 1.5 * scale, thin, egui::StrokeKind::Middle);
        }
        Icon::Restore => {
            let thin = Stroke::new(scale.max(1.0), color);
            painter.rect_stroke(Rect::from_min_max(p(5.0, 7.0), p(13.0, 15.0)), 1.5 * scale, thin, egui::StrokeKind::Middle);
            painter.add(Shape::line(vec![p(7.0, 5.0), p(15.0, 5.0), p(15.0, 13.0)], thin));
        }
        Icon::Close => {
            let thin = Stroke::new(scale.max(1.0), color);
            painter.line_segment([p(5.0, 5.0), p(15.0, 15.0)], thin);
            painter.line_segment([p(15.0, 5.0), p(5.0, 15.0)], thin);
        }
    }
}

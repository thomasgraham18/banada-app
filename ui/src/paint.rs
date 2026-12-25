//! Low-level drawing: neon lines and outlines (the Line Igloo glow), glowing
//! text, the neon igloo, the app's line icons and text cut to a width.
//! egui can't blur or fill with a gradient, so glows are layered strokes
//! and gradients are meshes (triangles with a colour per corner).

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

/// The old brand gradient, now cyan to violet at `t`, with `alpha` (0 to 1).
/// Line Igloo uses no gradient fills; this is for the rare thin accent.
pub fn brand(t: f32, alpha: f32) -> Color32 {
    accent().lerp_to_gamma(crate::pal::violet(), t).gamma_multiply(alpha)
}

/// A soft round glow that fades out to nothing at `radius`.
pub fn glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    // Rings from the centre outwards, with how much of the colour each keeps.
    const RINGS: [(f32, f32); 5] = [(0.0, 1.0), (0.25, 0.78), (0.5, 0.42), (0.75, 0.14), (1.0, 0.0)];
    const STEPS: usize = 48;
    let color = color.gamma_multiply(crate::look().glow);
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

// ------------------------------------------------------------- Neon lines ---
//
// egui can't blur, so a neon glow is faked by drawing the same line a few
// times underneath, wider and fainter each time.

/// The halo layers under a neon line: (extra width, opacity).
const HALO: [(f32, f32); 3] = [(9.0, 0.07), (5.0, 0.13), (2.5, 0.25)];

/// `HALO` as strong as the theme glows: not at all on a light ground.
fn halo() -> [(f32, f32); 3] {
    let glow = crate::look().glow;
    HALO.map(|(extra, alpha)| (extra, alpha * glow))
}

/// An open line (a polyline) in `color`, `width` wide, with a neon glow.
pub fn neon_line(painter: &Painter, points: Vec<Pos2>, width: f32, color: Color32) {
    for (extra, alpha) in halo() {
        painter.add(Shape::line(points.clone(), Stroke::new(width + extra, color.gamma_multiply(alpha))));
    }
    painter.add(Shape::line(points, Stroke::new(width, color)));
}

/// A closed outline with a neon glow.
pub fn neon_closed(painter: &Painter, points: Vec<Pos2>, width: f32, color: Color32) {
    for (extra, alpha) in halo() {
        painter.add(Shape::closed_line(points.clone(), Stroke::new(width + extra, color.gamma_multiply(alpha))));
    }
    painter.add(Shape::closed_line(points, Stroke::new(width, color)));
}

/// A square outline that glows outside and in (the guide's
/// `box-shadow: 0 0 14px c, inset 0 0 14px c`), scaled by `strength`
/// (0 = a plain line, 1 = full glow).
pub fn neon_rect(painter: &Painter, rect: Rect, width: f32, color: Color32, strength: f32) {
    let strength = strength * crate::look().glow;
    // Small things keep a corner in proportion.
    let corner = f32::from(crate::radius::CARD).min(rect.width().min(rect.height()) / 4.0).max(0.0);
    if strength > 0.0 {
        // Outside: rings that fade outwards.
        for i in 1..=6 {
            let d = i as f32 * 1.6;
            let alpha = 0.16 * strength * (1.0 - i as f32 / 7.0);
            painter.rect_stroke(rect.expand(d), corner + d, Stroke::new(1.6, color.gamma_multiply(alpha)), egui::StrokeKind::Middle);
        }
        // Inside: the same, fainter.
        for i in 1..=5 {
            let d = i as f32 * 1.6;
            if rect.width() <= 2.0 * d || rect.height() <= 2.0 * d {
                break;
            }
            let alpha = 0.09 * strength * (1.0 - i as f32 / 6.0);
            painter.rect_stroke(rect.shrink(d), (corner - d).max(0.0), Stroke::new(1.6, color.gamma_multiply(alpha)), egui::StrokeKind::Middle);
        }
    }
    painter.rect_stroke(rect, corner, Stroke::new(width, color), egui::StrokeKind::Inside);
}

/// A circle outline with a neon glow (the changelog's timeline nodes).
pub fn neon_circle(painter: &Painter, center: Pos2, radius: f32, width: f32, color: Color32) {
    for (extra, alpha) in halo() {
        painter.circle_stroke(center, radius, Stroke::new(width + extra, color.gamma_multiply(alpha)));
    }
    painter.circle_stroke(center, radius, Stroke::new(width, color));
}

/// Text with a soft halo in `glow` behind it: the script titles' coral
/// glow. `pos` and `anchor` place it as `Painter::text` does. Returns its
/// rect.
pub fn glow_text(
    painter: &Painter,
    pos: Pos2,
    anchor: egui::Align2,
    text: &str,
    font: FontId,
    color: Color32,
    glow: Color32,
) -> Rect {
    let galley = painter.layout_no_wrap(text.to_owned(), font, color);
    let rect = anchor.anchor_size(pos, galley.size());
    glow_galley(painter, rect.min, &galley, glow);
    painter.galley(rect.min, galley, color);
    rect
}

/// The halo behind already laid-out text: copies of it in `glow`, faint,
/// in a ring around where it will be drawn.
pub fn glow_galley(painter: &Painter, pos: Pos2, galley: &std::sync::Arc<egui::Galley>, glow: Color32) {
    text_halo(painter, pos, galley, glow, 1.0);
}

/// The soft light round a line of text, painted under it. Text lands on whole
/// pixels, so the rings stand a pixel or so apart and a big number has more of
/// them: few and far apart they show as blocky copies.
pub fn text_halo(painter: &Painter, pos: Pos2, galley: &std::sync::Arc<egui::Galley>, glow: Color32, strength: f32) {
    let strength = strength * crate::look().glow;
    let pixel = 1.0 / painter.ctx().pixels_per_point();
    let reach = (galley.size().y * 0.08).clamp(pixel, 6.0);
    let rings = ((reach / pixel).round() as usize).clamp(2, 6);
    for ring in (1..=rings).rev() {
        let out = ring as f32 / rings as f32;
        let turns = 8 + 2 * ring;
        // Fades outwards; the same light however many copies carry it.
        let alpha = 2.6 * (1.0 - 0.85 * out) / (turns * rings) as f32;
        for k in 0..turns {
            let a = std::f32::consts::TAU * (k as f32 + 0.5 * (ring % 2) as f32) / turns as f32;
            painter.galley_with_override_text_color(pos + vec2(a.cos(), a.sin()) * reach * out, galley.clone(), glow.gamma_multiply(alpha * strength));
        }
    }
}

/// The neon igloo: a line drawing scaled to fit `rect` (keeping its
/// shape), centred. Cyan dome and bricks, violet ground, a coral door as
/// its only warm light, a few stars. Drawn on a 420 x 300 grid, like the
/// mockup's SVG.
pub fn igloo(painter: &Painter, rect: Rect) {
    let scale = (rect.width() / 420.0).min(rect.height() / 300.0);
    let origin = rect.center() - vec2(210.0, 150.0) * scale;
    let p = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let w = |width: f32| (width * scale).max(1.0);
    // An arc around (cx, cy) from `from` to `to` degrees (0 = right, -90 = up).
    let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| -> Vec<Pos2> {
        let steps = 64;
        (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                p(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    };

    // Stars first, so everything else is drawn over them.
    for (x, y, r) in [(40.0, 40.0, 2.0), (110.0, 22.0, 1.5), (340.0, 30.0, 2.0), (388.0, 80.0, 1.5), (70.0, 96.0, 1.5)] {
        painter.circle_filled(p(x, y), r * scale, crate::pal::warm_white().gamma_multiply(0.85));
    }

    // The dome: three arcs, the inner ones fainter.
    neon_line(painter, arc(210.0, 260.0, 170.0, 180.0, 360.0), w(3.0), crate::pal::cyan());
    neon_line(painter, arc(210.0, 260.0, 130.0, 180.0, 360.0), w(3.0), crate::pal::cyan().gamma_multiply(0.55));
    neon_line(painter, arc(210.0, 260.0, 90.0, 180.0, 360.0), w(3.0), crate::pal::cyan().gamma_multiply(0.40));
    // The bricks' joints.
    let joint = Stroke::new(w(2.0), crate::pal::cyan().gamma_multiply(0.30));
    for (a, b) in [
        ((165.0, 130.0), (150.0, 260.0)),
        ((210.0, 90.0), (210.0, 260.0)),
        ((255.0, 130.0), (270.0, 260.0)),
        ((110.0, 190.0), (95.0, 260.0)),
        ((310.0, 190.0), (325.0, 260.0)),
    ] {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], joint);
    }
    // The ground.
    neon_line(painter, vec![p(20.0, 262.0), p(400.0, 262.0)], w(3.0), crate::pal::violet());

    // The door: an outer arch and a lit inner one.
    let mut outer = vec![p(255.0, 262.0)];
    outer.extend(arc(291.0, 212.0, 36.0, 180.0, 360.0));
    outer.push(p(327.0, 262.0));
    let mut inner = vec![p(274.0, 262.0)];
    inner.extend(arc(291.0, 216.0, 17.0, 180.0, 360.0));
    inner.push(p(308.0, 262.0));
    // The doorway's light first, under the lines.
    painter.add(Shape::convex_polygon(inner.clone(), crate::pal::coral().gamma_multiply(0.25), Stroke::NONE));
    neon_line(painter, outer, w(4.0), crate::pal::coral());
    neon_line(painter, inner, w(4.0), crate::pal::coral());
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
    /// Send files: Download, the other way up.
    Upload,
    /// Activity: a pulse line.
    Pulse,
    /// Activity, on the signpost: a bell.
    Bell,
    /// Settings: three sliders.
    Sliders,
    /// WinUtil: a spanner.
    Wrench,
    /// A server (the admin tool).
    Server,
    /// Check my PC: a screen on its foot.
    Monitor,
    /// Disk space: a drive with its light.
    Drive,
    /// Request help: a lifebuoy.
    Lifebuoy,
    /// Mini-games: a die.
    Games,
    /// Fold or unfold the sidebar: a window with its left part split off.
    Sidebar,
    ChevronRight,
    /// The music player's buttons.
    Play,
    Pause,
    Previous,
    Next,
    Shuffle,
    Repeat,
    /// Repeating one song.
    RepeatOne,
    /// A song without a cover: a note.
    Note,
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
        Icon::Upload => {
            line(vec![p(10.0, 13.0), p(10.0, 3.0)]);
            line(vec![p(6.0, 7.0), p(10.0, 3.0), p(14.0, 7.0)]);
            line(vec![p(3.0, 13.5), p(3.0, 17.0), p(17.0, 17.0), p(17.0, 13.5)]);
        }
        Icon::Pulse => {
            line(vec![p(2.0, 10.0), p(6.0, 10.0), p(8.5, 4.0), p(11.5, 16.0), p(14.0, 10.0), p(18.0, 10.0)]);
        }
        Icon::Sliders => {
            for (y, knob) in [(5.0, 13.0), (10.0, 7.0), (15.0, 12.0)] {
                line(vec![p(2.5, y), p(17.5, y)]);
                painter.rect_filled(Rect::from_center_size(p(knob, y), Vec2::splat(4.2 * scale)), 0.0, color);
            }
        }
        Icon::Wrench => {
            closed(vec![
                p(3.0, 14.5), p(8.8, 8.7), p(8.5, 6.3), p(9.6, 4.0), p(11.9, 2.8), p(14.6, 3.1), p(11.8, 5.9), p(12.2, 7.8),
                p(14.1, 8.2), p(16.9, 5.4), p(17.2, 8.1), p(16.0, 10.4), p(13.7, 11.5), p(11.3, 11.2), p(5.5, 17.0), p(4.3, 17.0),
                p(3.0, 15.7),
            ]);
        }
        Icon::Server => {
            for top in [3.0, 11.0] {
                closed(vec![p(3.0, top), p(17.0, top), p(17.0, top + 6.0), p(3.0, top + 6.0)]);
                painter.circle_filled(p(6.0, top + 3.0), 1.1 * scale, color);
            }
        }
        Icon::Monitor => {
            closed(vec![p(2.5, 3.5), p(17.5, 3.5), p(17.5, 13.5), p(2.5, 13.5)]);
            line(vec![p(10.0, 13.5), p(10.0, 17.0)]);
            line(vec![p(6.5, 17.0), p(13.5, 17.0)]);
        }
        Icon::Drive => {
            closed(vec![p(3.0, 6.0), p(17.0, 6.0), p(17.0, 14.0), p(3.0, 14.0)]);
            line(vec![p(5.5, 10.0), p(11.0, 10.0)]);
            painter.circle_filled(p(14.0, 10.0), 1.1 * scale, color);
        }
        Icon::Games => {
            closed(vec![p(3.5, 3.5), p(16.5, 3.5), p(16.5, 16.5), p(3.5, 16.5)]);
            for (x, y) in [(7.0, 7.0), (13.0, 7.0), (10.0, 10.0), (7.0, 13.0), (13.0, 13.0)] {
                painter.circle_filled(p(x, y), 1.1 * scale, color);
            }
        }
        Icon::Lifebuoy => {
            for r in [7.5, 3.0] {
                closed(vec![p(10.0 - r, 10.0 - r), p(10.0 + r, 10.0 - r), p(10.0 + r, 10.0 + r), p(10.0 - r, 10.0 + r)]);
            }
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                line(vec![p(10.0 + 3.0 * x, 10.0 + 3.0 * y), p(10.0 + 7.5 * x, 10.0 + 7.5 * y)]);
            }
        }
        Icon::Bell => {
            closed(vec![
                p(5.0, 13.0), p(5.0, 6.0), p(7.5, 6.0), p(7.5, 3.5), p(12.5, 3.5), p(12.5, 6.0), p(15.0, 6.0), p(15.0, 13.0),
                p(17.0, 13.0), p(17.0, 15.5), p(3.0, 15.5), p(3.0, 13.0),
            ]);
            line(vec![p(8.2, 18.0), p(11.8, 18.0)]);
        }
        Icon::Sidebar => {
            painter.rect_filled(Rect::from_min_max(p(2.5, 4.0), p(7.5, 16.0)), 0.0, color.gamma_multiply(0.45));
            closed(vec![p(2.5, 4.0), p(17.5, 4.0), p(17.5, 16.0), p(2.5, 16.0)]);
            line(vec![p(7.5, 4.0), p(7.5, 16.0)]);
        }
        Icon::ChevronRight => {
            line(vec![p(8.0, 5.0), p(13.0, 10.0), p(8.0, 15.0)]);
        }
        Icon::Play => {
            closed(vec![p(6.0, 4.0), p(16.0, 10.0), p(6.0, 16.0)]);
        }
        Icon::Pause => {
            for x in [7.0, 13.0] {
                line(vec![p(x, 4.5), p(x, 15.5)]);
            }
        }
        Icon::Previous => {
            line(vec![p(4.5, 5.0), p(4.5, 15.0)]);
            closed(vec![p(15.5, 5.0), p(7.5, 10.0), p(15.5, 15.0)]);
        }
        Icon::Next => {
            line(vec![p(15.5, 5.0), p(15.5, 15.0)]);
            closed(vec![p(4.5, 5.0), p(12.5, 10.0), p(4.5, 15.0)]);
        }
        Icon::Shuffle => {
            for (from, to) in [(6.0, 14.0), (14.0, 6.0)] {
                line(vec![p(2.5, from), p(6.0, from), p(12.0, to), p(17.0, to)]);
                line(vec![p(14.5, to - 2.5), p(17.0, to), p(14.5, to + 2.5)]);
            }
        }
        Icon::Repeat | Icon::RepeatOne => {
            line(vec![p(3.5, 10.0), p(3.5, 6.0), p(16.0, 6.0)]);
            line(vec![p(13.5, 3.5), p(16.0, 6.0), p(13.5, 8.5)]);
            line(vec![p(16.5, 10.0), p(16.5, 14.0), p(4.0, 14.0)]);
            line(vec![p(6.5, 11.5), p(4.0, 14.0), p(6.5, 16.5)]);
            if matches!(icon, Icon::RepeatOne) {
                line(vec![p(9.0, 9.0), p(10.5, 8.0), p(10.5, 12.0)]);
            }
        }
        Icon::Note => {
            line(vec![p(8.0, 14.5), p(8.0, 4.5), p(15.0, 3.0), p(15.0, 13.0)]);
            painter.circle_stroke(p(5.8, 14.5), 2.2 * scale, stroke);
            painter.circle_stroke(p(12.8, 13.0), 2.2 * scale, stroke);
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

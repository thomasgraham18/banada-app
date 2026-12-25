//! Blocky neon pieces: the glass cube, keys with a solid lower edge, and tabs
//! with a cube on them. Square corners, sized in the drawings' units like
//! `pieces`, and coloured only from the running theme.

use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo};

use crate::{
    feel::bounce,
    fit,
    fonts::mono_bold,
    look, pal,
    pieces::{focus_ring, glyph, Glyph, Size},
};

/// A cube is this much taller than it is wide.
pub const CUBE_HIGH: f32 = 1.12;
/// The corner of everything here, in units.
pub const CORNER: f32 = 7.0;

/// `color` laid on the page's ground, `share` of the way there.
pub fn on_ground(color: Color32, share: f32) -> Color32 {
    look().ground.lerp_to_gamma(color, share)
}

/// A glass cube in `rect`, `color` filling it from the bottom to `lit` (0: an
/// empty one, drawn in the page's lines).
pub fn cube(painter: &Painter, rect: Rect, color: Color32, lit: f32) {
    let at = |x: f32, y: f32| pos2(rect.left() + rect.width() * x / 100.0, rect.top() + rect.height() * y / 112.0);
    let lit = lit.clamp(0.0, 1.0);
    let edge = if lit > 0.0 { color } else { look().line.gamma_multiply(0.8) };
    let line = (rect.width() * 0.032).max(1.0);
    let outline = vec![at(50.0, 4.0), at(96.0, 29.0), at(96.0, 83.0), at(50.0, 108.0), at(4.0, 83.0), at(4.0, 29.0)];
    let glow = look().glow;
    if lit > 0.0 && glow > 0.0 {
        for (wide, strength) in [(4.5, 0.08), (2.6, 0.16)] {
            painter.add(Shape::closed_line(outline.clone(), Stroke::new(line * wide, color.gamma_multiply(strength * glow))));
        }
    }
    painter.add(Shape::convex_polygon(outline.clone(), on_ground(look().line, 0.12), Stroke::NONE));
    if lit > 0.0 {
        let level = at(0.0, 108.0 - 104.0 * lit).y;
        let filled = painter.with_clip_rect(Rect::from_min_max(pos2(rect.left(), level), rect.max).intersect(painter.clip_rect()));
        let face = |points: Vec<Pos2>, share: f32| {
            filled.add(Shape::convex_polygon(points, on_ground(color, share), Stroke::NONE));
        };
        face(vec![at(50.0, 4.0), at(96.0, 29.0), at(50.0, 54.0), at(4.0, 29.0)], 0.56);
        face(vec![at(4.0, 29.0), at(50.0, 54.0), at(50.0, 108.0), at(4.0, 83.0)], 0.42);
        face(vec![at(96.0, 29.0), at(50.0, 54.0), at(50.0, 108.0), at(96.0, 83.0)], 0.34);
    }
    let thin = Stroke::new((line * 0.4).max(0.5), edge.gamma_multiply(0.45));
    for part in [
        [at(4.0, 56.0), at(50.0, 81.0)],
        [at(50.0, 81.0), at(96.0, 56.0)],
        [at(27.0, 41.5), at(27.0, 95.5)],
        [at(73.0, 41.5), at(73.0, 95.5)],
        [at(27.0, 16.5), at(73.0, 41.5)],
        [at(73.0, 16.5), at(27.0, 41.5)],
    ] {
        painter.line_segment(part, thin);
    }
    let stroke = Stroke::new(line, edge);
    painter.add(Shape::closed_line(outline, stroke));
    painter.add(Shape::line(vec![at(4.0, 29.0), at(50.0, 54.0), at(96.0, 29.0)], stroke));
    painter.line_segment([at(50.0, 54.0), at(50.0, 108.0)], stroke);
}

/// What a key is for, which says how it looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Cap {
    /// The page's one main button: filled coral.
    Call,
    /// Something done to what is looked at, outlined in its colour.
    Key(Color32),
    /// Going somewhere else: a thin box with no lower edge.
    Quiet,
}

/// A square button; `words` are written in capitals and are its accessible
/// name. True when pressed.
pub fn key(ui: &mut Ui, size: Size, words: &str, cap: Cap, small: bool, icon: Option<Glyph>) -> bool {
    let enabled = ui.is_enabled();
    let (high, lip, pad, units) = match cap {
        Cap::Call => (60.0, 6.0, 34.0, 21.0),
        Cap::Key(_) if small => (40.0, 4.0, 14.0, 14.0),
        Cap::Key(_) => (50.0, 5.0, 20.0, 15.0),
        Cap::Quiet => (44.0, 0.0, 18.0, 15.0),
    };
    let (high, lip, pad) = (size.px(high), size.px(lip), size.px(pad));
    let before = if icon.is_some() { size.px(30.0) } else { 0.0 };
    let room = (ui.max_rect().width() - 2.0 * pad - before).max(1.0);
    let galley = fit::line(ui.painter(), room, fit::LEAST_TEXT, size.font(mono_bold, units), 0.07, Color32::PLACEHOLDER, &words.to_uppercase());
    let wide = galley.size().x + before + 2.0 * pad;
    let (all, response) = ui.allocate_exact_size(vec2(wide, high + lip), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let hot = enabled && response.hovered();
    // Pressed, the cap sinks onto its edge.
    let down = if response.is_pointer_button_down_on() {
        lip.max(size.px(2.0))
    } else if enabled {
        bounce(ui, &response).clamp(0.0, lip)
    } else {
        0.0
    };
    let face = Rect::from_min_size(all.min + vec2(0.0, down), vec2(wide, high));
    let (mut fill, mut line, mut edge, mut ink) = match cap {
        Cap::Call => (pal::coral(), pal::coral(), on_ground(pal::coral(), 0.6), pal::on_fill()),
        Cap::Key(color) => (on_ground(color, if hot { 0.16 } else { 0.05 }), color, color, color),
        Cap::Quiet => {
            let color = if hot { pal::cyan() } else { pal::text() };
            (look().ground, if hot { color } else { look().line }, look().line, color)
        }
    };
    if !enabled {
        let dim = |c: Color32| on_ground(c, 0.45);
        (fill, line, edge) = (if cap == Cap::Call { dim(fill) } else { fill }, dim(line), dim(edge));
        ink = if cap == Cap::Call { pal::on_fill() } else { dim(ink) };
    }
    let painter = ui.painter();
    let radius = size.px(CORNER);
    let glow = look().glow;
    if cap == Cap::Call && enabled && glow > 0.0 {
        fit::soft(painter, face, radius, pal::coral().gamma_multiply(0.5 * glow), size.px(if hot { 30.0 } else { 20.0 }), false);
    }
    if lip > 0.0 {
        painter.rect_filled(Rect::from_min_size(all.min + vec2(0.0, lip), vec2(wide, high)), radius, edge);
    }
    painter.rect_filled(face, radius, fill);
    let thick = if cap == Cap::Quiet { 1.0 } else { 2.0 };
    painter.rect_stroke(face, radius, Stroke::new(size.px(thick).max(1.0), line), StrokeKind::Inside);
    if let Some(icon) = icon {
        let square = Rect::from_min_size(pos2(face.left() + pad, face.center().y - size.px(10.5)), egui::Vec2::splat(size.px(21.0)));
        glyph(painter, square, icon, ink);
    }
    painter.galley_with_override_text_color(pos2(face.left() + pad + before, face.center().y - galley.size().y / 2.0), galley, ink);
    focus_ring(painter, size, face, &response);
    pointer(response, enabled).clicked()
}

fn pointer(response: Response, enabled: bool) -> Response {
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The width the tabs of these names take in one row.
pub fn tabs_width(ui: &Ui, size: Size, names: &[&str]) -> f32 {
    let words: f32 = names.iter().map(|name| tab_words(ui, size, name).size().x + tab_around(size)).sum();
    words + tab_gap(size) * names.len().saturating_sub(1) as f32
}

fn tab_words(ui: &Ui, size: Size, name: &str) -> std::sync::Arc<egui::Galley> {
    let spacing = if size.narrow() { 0.02 } else { 0.07 };
    fit::line(ui.painter(), f32::INFINITY, fit::LEAST_TEXT, size.font(mono_bold, 15.0), spacing, Color32::PLACEHOLDER, &name.to_uppercase())
}

/// Everything of a tab that isn't its words.
fn tab_around(size: Size) -> f32 {
    size.px(if size.narrow() { 10.0 + 26.0 + 7.0 + 10.0 } else { 12.0 + 26.0 + 9.0 + 16.0 })
}

fn tab_gap(size: Size) -> f32 {
    size.px(if size.narrow() { 8.0 } else { 12.0 })
}

/// Block tabs, each with a cube of its colour; the chosen one is lit. They go
/// on to another row when short of room.
pub fn tabs(ui: &mut Ui, size: Size, items: &[(&str, Color32)], chosen: Option<usize>) -> Option<usize> {
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tab_gap(size), size.px(10.0));
        for (i, &(name, color)) in items.iter().enumerate() {
            let on = chosen == Some(i);
            let galley = tab_words(ui, size, name);
            let high = size.px(if size.narrow() { 44.0 } else { 48.0 });
            let lip = size.px(4.0);
            let wide = galley.size().x + tab_around(size);
            let (all, response) = ui.allocate_exact_size(vec2(wide, high + lip), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
            let face = Rect::from_min_size(all.min, vec2(wide, high));
            let painter = ui.painter();
            let radius = size.px(CORNER);
            let glow = look().glow;
            if on && glow > 0.0 {
                fit::soft(painter, face, radius, color.gamma_multiply(0.45 * glow), size.px(14.0), false);
            }
            let (line, edge, ink) = match (on, response.hovered()) {
                (true, _) => (color, color, color),
                (false, true) => (look().line, on_ground(look().line, 0.5), pal::text()),
                (false, false) => (look().line, on_ground(look().line, 0.5), pal::muted()),
            };
            painter.rect_filled(face.translate(vec2(0.0, lip)), radius, edge);
            painter.rect_filled(face, radius, on_ground(color, 0.04));
            painter.rect_stroke(face, radius, Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
            let left = face.left() + size.px(if size.narrow() { 10.0 } else { 12.0 });
            let side = size.px(26.0);
            cube(painter, Rect::from_min_size(pos2(left, face.center().y - side * CUBE_HIGH / 2.0), vec2(side, side * CUBE_HIGH)), color, 1.0);
            let x = left + side + size.px(if size.narrow() { 7.0 } else { 9.0 });
            painter.galley_with_override_text_color(pos2(x, face.center().y - galley.size().y / 2.0), galley, ink);
            focus_ring(painter, size, face, &response);
            if pointer(response, true).clicked() {
                pressed = Some(i);
            }
        }
    });
    pressed
}

/// A row of little blocks, the first `filled` of `count` in `color`.
pub fn squares(ui: &mut Ui, size: Size, count: usize, filled: usize, color: Color32) {
    let (side, gap) = (size.px(12.0), size.px(3.0));
    let wide = count as f32 * (side + gap) - gap;
    let (rect, _) = ui.allocate_exact_size(vec2(wide.max(0.0), side + size.px(3.0)), Sense::hover());
    let painter = ui.painter();
    for i in 0..count {
        let at = Rect::from_min_size(rect.min + vec2(i as f32 * (side + gap), 0.0), egui::Vec2::splat(side));
        if i < filled {
            painter.rect_filled(at.translate(vec2(0.0, size.px(3.0))), size.px(2.0), on_ground(color, 0.55));
            painter.rect_filled(at, size.px(2.0), color);
        } else {
            painter.rect_stroke(at, size.px(2.0), Stroke::new(1.0, look().line), StrokeKind::Inside);
        }
    }
}

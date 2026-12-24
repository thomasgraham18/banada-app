//! A name over a roof: who lives there and one line about them, in an outline
//! of their colour. It never gets smaller than about 13 points.

use eframe::egui::{vec2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

use super::layout::Layout;

/// The least size of anything written on screen, in points.
const LEAST: f32 = 13.0;
/// A name and the line under it, in the village's units.
pub const PLATE_NAME: f32 = 26.0;
const LINE: f32 = 19.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Plate {
    pub name: String,
    /// One line about them; left out where there is no room.
    pub line: String,
    pub colour: Color32,
    /// A dot before the line: they are doing it now.
    pub live: bool,
    /// Its owner is away: quieter.
    pub away: bool,
    /// For a goal: how much is raised, 0 to 1, as a bar. Its name takes the
    /// plate's colour.
    pub raised: Option<f32>,
    /// Above its point (over a roof) or below it (under a site).
    pub above: bool,
    /// Room kept left and right of the name for the caller's own marks.
    pub lead: f32,
    pub tail: f32,
    /// Its line stays where others lose theirs for want of room.
    pub keep_line: bool,
    /// One row: the line beside the name, in the plate's colour, and never
    /// left out.
    pub beside: bool,
}

/// Where a plate went: the whole of it, and the name between its marks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub rect: Rect,
    pub name: Rect,
}

impl Plate {
    pub fn new(name: impl Into<String>, line: impl Into<String>, colour: Color32) -> Plate {
        Plate { name: name.into(), line: line.into(), colour, live: false, away: false, raised: None, above: true, lead: 0.0, tail: 0.0, keep_line: false, beside: false }
    }
}

/// Where `plate` would be, painted at `at`.
pub fn bounds(painter: &Painter, layout: &Layout, at: Pos2, plate: &Plate) -> Rect {
    set(painter, layout, at, plate, false).rect
}

/// Paint `plate` at `at` on screen.
pub fn plate(painter: &Painter, layout: &Layout, at: Pos2, plate: &Plate) -> Placed {
    set(painter, layout, at, plate, true)
}

fn set(painter: &Painter, layout: &Layout, at: Pos2, plate: &Plate, draw: bool) -> Placed {
    let look = crate::look();
    let s = layout.scale;
    let terse = layout.small() || layout.crowded();
    let name_size = (PLATE_NAME * layout.words()).max(if layout.small() { 13.5 } else { 15.0 });
    let name_size = if terse { (name_size * 0.86).max(LEAST) } else { name_size }.round();
    let line_size = (LINE * layout.words()).max(12.5).max(LEAST).round();
    let name_colour = if plate.raised.is_some() {
        plate.colour
    } else if plate.away {
        look.text_body
    } else {
        look.text
    };
    let line_colour = match () {
        _ if plate.away => look.muted,
        _ if plate.beside => plate.colour,
        _ => look.text_body,
    };
    let text = |words: &str, font: FontId, colour: Color32| painter.layout_no_wrap(words.to_owned(), font, colour);
    let name = text(&plate.name, crate::text_strong(name_size), name_colour);
    // The line goes when space is short; a goal keeps its bar.
    let line = (!plate.line.is_empty() && (!terse || plate.keep_line || plate.beside)).then(|| text(&plate.line, crate::text_medium(line_size), line_colour));
    let dot = if plate.live && line.is_some() { 20.0 * s.max(0.5) } else { 0.0 };
    let (across, down) = if terse { (14.0, 5.0) } else { (20.0, 8.0) };
    let pad = vec2((across * s).max(6.0), (down * s).max(2.0));
    let bar = plate.raised.map(|_| (7.0 * s).max(4.0));
    let line_width = line.as_ref().map_or(0.0, |l| l.size().x + dot);
    let named = plate.lead + name.size().x + plate.tail;
    let gap = if plate.beside && line.is_some() { name_size * 0.35 } else { 0.0 };
    let width = if plate.beside { named + gap + line_width } else { named.max(line_width) } + pad.x * 2.0;
    let high = pad.y * 2.0
        + name.size().y * 0.95
        + line.as_ref().filter(|_| !plate.beside).map_or(0.0, |l| l.size().y * 0.98)
        + bar.map_or(0.0, |b| b * 2.0);
    let top = if plate.above { at.y - high } else { at.y };
    // Kept inside the scene, however near its edge the thing stands.
    let edges = layout.scene.shrink(2.0);
    let middle = at.x.max(edges.left() + width / 2.0).min(edges.right() - width / 2.0);
    let rect = Rect::from_min_size(Pos2::new(middle - width / 2.0, top), vec2(width, high));
    let mut y = rect.top() + pad.y - name.size().y * 0.03;
    // On one row the name comes first, on two each is in the middle.
    let name_left = if plate.beside { rect.left() + pad.x } else { middle - named / 2.0 } + plate.lead;
    let name_at = Rect::from_min_size(Pos2::new(name_left, y), name.size());
    let placed = Placed { rect, name: name_at };
    if !draw {
        return placed;
    }
    let radius = (14.0 * s).max(6.0);
    let edge = if plate.away { plate.colour.lerp_to_gamma(look.selected, 0.55) } else { plate.colour };
    if !plate.away && look.glow > 0.0 {
        for (grow, strength) in [(2.0, 0.16), (5.0, 0.08)] {
            let halo = Stroke::new((grow * s).max(1.0), edge.gamma_multiply(strength));
            painter.rect_stroke(rect.expand((grow * s).max(1.0)), radius + grow * s, halo, StrokeKind::Middle);
        }
    }
    painter.rect(rect, radius, look.field.gamma_multiply(0.86), Stroke::new((2.0 * s).max(1.0), edge), StrokeKind::Inside);
    painter.galley(name_at.min, name.clone(), name_colour);
    if plate.beside {
        if let Some(line) = line {
            let top = y + (name.size().y - line.size().y) / 2.0;
            painter.galley(Pos2::new(name_at.right() + plate.tail + gap + dot, top), line, line_colour);
        }
        return placed;
    }
    y += name.size().y * 0.95;
    if let Some(line) = line {
        let left = middle - line_width / 2.0;
        if dot > 0.0 {
            painter.circle_filled(Pos2::new(left + dot * 0.28, y + line.size().y / 2.0), dot * 0.28, look.mint);
        }
        let high = line.size().y;
        painter.galley(Pos2::new(left + dot, y), line, line_colour);
        y += high * 0.98;
    }
    if let (Some(raised), Some(bar)) = (plate.raised, bar) {
        let track = Rect::from_min_size(Pos2::new(rect.left() + pad.x, y + bar * 0.6), vec2(width - pad.x * 2.0, bar));
        painter.rect_filled(track, bar / 2.0, look.line_soft);
        let filled = track.with_max_x(track.left() + track.width() * raised.clamp(0.0, 1.0));
        painter.rect_filled(filled, bar / 2.0, plate.colour);
    }
    placed
}

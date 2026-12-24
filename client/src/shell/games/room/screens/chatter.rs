//! What the buddies say at the small games' table: a bubble over a head.

use banada_ui::{self as kit, text};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Stroke, StrokeKind};

/// The same line for the same moment, so that it holds still between frames.
/// `seed`: something that changes when the moment does.
pub fn pick<'a>(lines: &[&'a str], seed: u64) -> &'a str {
    let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    lines
        .get(mixed as usize % lines.len().max(1))
        .copied()
        .unwrap_or_default()
}

/// A speech bubble whose tail ends at `mouth`, above the speaker.
pub fn bubble(painter: &egui::Painter, mouth: Pos2, say: &str, color: Color32) {
    if say.is_empty() {
        return;
    }
    let galley = painter.layout(say.to_owned(), text(13.0), kit::pal::warm_white(), 170.0);
    let size = galley.size() + vec2(18.0, 10.0);
    let clip = painter.clip_rect();
    // Kept inside the picture, however near its edge the speaker sits.
    let left = (mouth.x - size.x / 2.0).clamp(
        clip.left() + 2.0,
        (clip.right() - size.x - 2.0).max(clip.left() + 2.0),
    );
    let top = (mouth.y - 8.0 - size.y).max(clip.top() + 2.0);
    let rect = Rect::from_min_size(pos2(left, top), size);
    painter.rect_filled(rect, 9.0, kit::look().ground);
    painter.rect_stroke(rect, 9.0, Stroke::new(1.5, color), StrokeKind::Inside);
    painter.line_segment(
        [pos2(mouth.x - 5.0, rect.bottom()), mouth],
        Stroke::new(1.5, color),
    );
    painter.galley(rect.min + vec2(9.0, 5.0), galley, Color32::PLACEHOLDER);
}

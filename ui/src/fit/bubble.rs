//! A villager's words in an outlined bubble, with their name under them.

use std::sync::Arc;

use eframe::egui::{pos2, vec2, Color32, Galley, Painter, Rect, Shape, Stroke, StrokeKind};

use super::Fit;
use crate::{look, pal, spaced_job, text};

/// Where the bubble's point is: under it, this share of the way along, or at
/// its left side.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tail {
    Down(f32),
    Left,
}

/// Around the words, across and up and down, in units.
const PAD: (f32, f32) = (20.0, 14.0);
const NAME: f32 = 19.0;

impl Fit {
    fn said(self, painter: &Painter, width: f32, units: f32, who: &str, words: &str) -> (Arc<Galley>, Arc<Galley>) {
        let mut job = spaced_job(words, self.font(text, units), pal::warm_white(), 0.0);
        job.wrap.max_width = self.len(width - 2.0 * PAD.0);
        job.wrap.max_rows = usize::MAX;
        job.wrap.break_anywhere = false;
        let words = painter.layout_job(job);
        let who = painter.layout_job(spaced_job(who, self.font(text, NAME), pal::muted(), 0.0));
        (words, who)
    }

    /// How tall `bubble` comes out, in units.
    pub fn bubble_height(self, painter: &Painter, width: f32, units: f32, who: &str, words: &str) -> f32 {
        let (words, who) = self.said(painter, width, units, who, words);
        (words.size().y + who.size().y) / self.k + 2.0 * PAD.1 + 4.0
    }

    /// A bubble `width` units wide with its top left at `x`, `y`: the words,
    /// and `who` says them. Returns where it lies, in points.
    #[allow(clippy::too_many_arguments)]
    pub fn bubble(self, painter: &Painter, x: f32, y: f32, width: f32, units: f32, color: Color32, tail: Tail, who: &str, words: &str) -> Rect {
        let (said, name) = self.said(painter, width, units, who, words);
        let tall = self.bubble_height(painter, width, units, who, words);
        let rect = self.rect(x, y, width, tall);
        let line = Stroke::new(self.len(1.5).max(1.0), color);
        painter.rect_stroke(rect, self.len(16.0), line, StrokeKind::Inside);
        let size = self.len(13.0);
        let inset = vec2(line.width / 2.0, line.width / 2.0);
        let points = match tail {
            Tail::Down(share) => {
                let at = pos2(rect.left() + rect.width() * share, rect.bottom() - inset.y);
                [at - vec2(size, 0.0), at + vec2(0.0, size), at + vec2(size, 0.0)]
            }
            Tail::Left => {
                let at = pos2(rect.left() + inset.x, rect.top() + self.len(36.0).min(rect.height() / 2.0));
                [at - vec2(0.0, size), at - vec2(size, 0.0), at + vec2(0.0, size)]
            }
        };
        // Over the bubble's own edge, then the point's two sides.
        painter.add(Shape::convex_polygon(points.to_vec(), look().ground, Stroke::NONE));
        painter.add(Shape::line(points.to_vec(), line));
        let at = rect.min + self.vec(PAD.0, PAD.1);
        let under = at + vec2(0.0, said.size().y + self.len(4.0));
        painter.galley(at, said, pal::warm_white());
        painter.galley(under, name, pal::muted());
        rect
    }
}

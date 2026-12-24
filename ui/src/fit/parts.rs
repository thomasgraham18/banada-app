//! Parts that drawn pages share: the hanging neon sign, facts in rows, the
//! quiet care buttons and a state dot with its words. All sizes are units.

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Sense, Shape, Stroke, StrokeKind,
};

use super::{soft, Fit, LEAST_TEXT};
use crate::{look, pal, spaced_job, text, text_medium};

/// A neon sign that hangs on two chains: a double-lined plate and its words
/// in the script.
pub struct Sign<'a> {
    pub words: &'a str,
    pub color: Color32,
    /// The words' colour and their glow.
    pub ink: (Color32, Color32),
    pub size: f32,
    pub chain: Color32,
    /// How far in from each side the chains are, as a part of the width.
    pub chains: f32,
}

impl<'a> Sign<'a> {
    /// White words that glow in the sign's colour.
    pub fn new(words: &'a str, color: Color32, size: f32) -> Self {
        Sign { words, color, ink: (Color32::WHITE, color), size, chain: color.gamma_multiply(0.6), chains: 0.18 }
    }

    /// How wide the plate has to be for its words.
    pub fn width(&self, painter: &Painter, fit: Fit) -> f32 {
        let galley = painter.layout_no_wrap(self.words.to_owned(), crate::script(fit.size(self.size)), self.ink.0);
        galley.size().x / fit.k + 130.0
    }

    /// The plate at `x`, `y`, `w` by `h`, its chains reaching `hang` above it.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, painter: &Painter, fit: Fit, x: f32, y: f32, w: f32, h: f32, hang: f32) {
        let color = self.color;
        for at in [x + w * self.chains, x + w * (1.0 - self.chains)] {
            painter.line_segment([fit.pos(at, y - hang), fit.pos(at, y)], Stroke::new(fit.len(3.0).max(1.0), self.chain));
        }
        let (radius, inset) = (h * 0.2, h * 0.07);
        let plate = fit.rect(x, y, w, h);
        painter.rect_filled(plate, fit.len(radius), look().ground);
        fit.card(painter, plate, radius, h * 0.021, color, 1.0);
        let inner = fit.rect(x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset);
        painter.rect_stroke(inner, fit.len(radius - inset * 0.75), Stroke::new(fit.len(2.0).max(1.0), color.gamma_multiply(0.35)), StrokeKind::Inside);
        fit.title_in(painter, x + w / 2.0, y + h / 2.0 + 2.0, Align::Center, self.size, w - 70.0, self.ink, self.words);
    }
}

/// One row of `facts`.
pub struct Fact<'a> {
    pub name: &'a str,
    pub value: &'a str,
    /// The value's colour, when not the usual one.
    pub color: Option<Color32>,
}

impl<'a> Fact<'a> {
    pub fn new(name: &'a str, value: &'a str) -> Self {
        Fact { name, value, color: None }
    }
}

/// Names on the left, their values on the right (on more lines when long),
/// a thin line under each. `y` is the top. Returns how tall they are.
pub fn facts(painter: &Painter, fit: Fit, x: f32, y: f32, width: f32, size: f32, rows: &[Fact]) -> f32 {
    const PAD: f32 = 14.0;
    const GAP: f32 = 27.0;
    let line = Stroke::new(fit.len(1.5).max(1.0), look().line.gamma_multiply(0.4));
    let mut at = y;
    for row in rows {
        let name = painter.layout_job(spaced_job(row.name, fit.font(text, size), pal::muted(), 0.0));
        let mut job = spaced_job(row.value, fit.font(text, size), row.color.unwrap_or_else(pal::text), 0.0);
        job.halign = Align::Max;
        job.wrap.max_width = (fit.len(width - GAP) - name.size().x).max(fit.len(width * 0.3));
        job.wrap.max_rows = 8;
        let value = painter.layout_job(job);
        let tall = name.size().y.max(value.size().y) / fit.k;
        painter.galley(fit.pos(x, at + PAD), name, pal::muted());
        painter.galley(fit.pos(x + width, at + PAD), value, pal::text());
        at += tall + 2.0 * PAD;
        painter.hline(fit.pos(x, at).x..=fit.pos(x + width, at).x, fit.pos(x, at).y, line);
        at += 1.5;
    }
    at - y
}

/// The line drawings on care buttons and links.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Folder,
    Repair,
    Bin,
    Again,
    Find,
    /// A small triangle: folded, and open.
    Folded,
    Unfolded,
}

impl Glyph {
    /// Strokes on a board of 24 by 24.
    fn strokes(self) -> Vec<Vec<(f32, f32)>> {
        let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
            (0..=20)
                .map(|i| {
                    let a = (from + (to - from) * i as f32 / 20.0).to_radians();
                    (cx + r * a.cos(), cy + r * a.sin())
                })
                .collect()
        };
        match self {
            Glyph::Folder => vec![vec![(3.0, 7.0), (9.0, 7.0), (11.0, 9.0), (21.0, 9.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0), (9.0, 5.0)]],
            Glyph::Repair => {
                // A spanner: its open head, the handle to the lower left.
                let mut head = vec![(14.0, 6.0)];
                head.extend([(16.0, 3.5), (19.0, 3.0), (17.0, 6.0), (19.0, 8.0), (22.0, 6.0), (21.5, 9.0), (19.0, 11.0), (16.0, 11.0)]);
                head.extend([(8.0, 19.0), (6.5, 20.0), (5.0, 19.0), (4.0, 17.5), (5.0, 16.0), (13.0, 8.0), (14.0, 6.0)]);
                vec![head]
            }
            Glyph::Bin => vec![
                vec![(5.0, 7.0), (19.0, 7.0)],
                vec![(10.0, 7.0), (10.0, 4.0), (14.0, 4.0), (14.0, 7.0)],
                vec![(7.0, 7.0), (8.0, 20.0), (16.0, 20.0), (17.0, 7.0)],
                vec![(10.0, 11.0), (10.0, 16.0)],
                vec![(14.0, 11.0), (14.0, 16.0)],
            ],
            Glyph::Again => vec![
                arc(12.0, 12.0, 8.0, -7.0, -150.0),
                vec![(4.0, 4.0), (4.0, 9.0), (9.0, 9.0)],
                arc(12.0, 12.0, 8.0, 173.0, 30.0),
                vec![(20.0, 20.0), (20.0, 15.0), (15.0, 15.0)],
            ],
            Glyph::Find => vec![arc(10.0, 10.0, 6.0, 0.0, 360.0), vec![(15.0, 15.0), (20.0, 20.0)]],
            Glyph::Folded => vec![vec![(9.0, 6.0), (16.0, 12.0), (9.0, 18.0)]],
            Glyph::Unfolded => vec![vec![(6.0, 9.0), (12.0, 16.0), (18.0, 9.0)]],
        }
    }

    /// Drawn `size` units square about `center` (points).
    pub fn paint(self, painter: &Painter, fit: Fit, center: egui::Pos2, size: f32, color: Color32) {
        let k = fit.len(size) / 24.0;
        let stroke = Stroke::new((1.7 * k).max(1.0), color);
        for points in self.strokes() {
            painter.add(Shape::line(points.into_iter().map(|(x, y)| center + vec2(x - 12.0, y - 12.0) * k).collect(), stroke));
        }
    }
}

/// One of the quiet buttons under a thing: Repair, Uninstall and the like.
pub struct Care<'a> {
    pub glyph: Glyph,
    pub words: &'a str,
}

/// The care buttons sharing `rect`, the drawing over the words; one alone is
/// short and wide, the drawing beside. Returns the one clicked.
pub fn care(ui: &mut egui::Ui, fit: Fit, rect: Rect, buttons: &[Care], enabled: bool) -> Option<usize> {
    const GAP: f32 = 15.0;
    let alone = buttons.len() == 1;
    let gap = fit.len(GAP);
    let count = buttons.len().max(1) as f32;
    let wide = if alone { rect.width().min(fit.len(310.0)) } else { (rect.width() - gap * (count - 1.0)) / count };
    let mut clicked = None;
    for (i, button) in buttons.iter().enumerate() {
        let place = Rect::from_min_size(pos2(rect.left() + i as f32 * (wide + gap), rect.top()), vec2(wide, rect.height()));
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(place, ui.scope_id().with(("fit-care", button.words)), sense);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, button.words));
        let over = enabled && (response.hovered() || response.has_focus());
        let place = if over { place.translate(vec2(0.0, -fit.len(3.0))) } else { place };
        let painter = ui.painter();
        let radius = fit.len(21.0);
        let (line, mut ink) = if over { (crate::accent(), crate::accent()) } else { (look().line, pal::text_body()) };
        if over {
            soft(painter, place, radius, crate::accent().gamma_multiply(0.33 * look().glow), fit.len(24.0), false);
        }
        if !enabled {
            ink = ink.gamma_multiply(0.4);
        }
        painter.rect_stroke(place, radius, Stroke::new(fit.len(2.25).max(1.0), line), StrokeKind::Inside);
        let font = fit.font(text_medium, 24.0);
        let room = (place.width() - fit.len(if alone { 70.0 } else { 16.0 })).max(0.0);
        let galley = super::line(painter, room, LEAST_TEXT, font, 0.0, ink, button.words);
        let icon = fit.len(31.0);
        if alone {
            let left = place.center().x - (icon + fit.len(11.0) + galley.size().x) / 2.0;
            button.glyph.paint(painter, fit, pos2(left + icon / 2.0, place.center().y), 31.0, ink);
            painter.galley(pos2(left + icon + fit.len(11.0), place.center().y - galley.size().y / 2.0), galley, ink);
        } else {
            let top = place.center().y - (icon + fit.len(10.0) + galley.size().y) / 2.0;
            button.glyph.paint(painter, fit, pos2(place.center().x, top + icon / 2.0), 31.0, ink);
            painter.galley(pos2(place.center().x - galley.size().x / 2.0, top + icon + fit.len(10.0)), galley, ink);
        }
        if enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A glowing dot and its words in one colour, their middle at `y` and `x`
/// their left, middle or right by `align`, no wider than `most`. Returns
/// where they went.
#[allow(clippy::too_many_arguments)]
pub fn state(painter: &Painter, fit: Fit, x: f32, y: f32, align: Align, size: f32, color: Color32, most: f32, words: &str) -> Rect {
    let (dot, gap) = (fit.len(size * 0.27), fit.len(size * 0.53));
    let room = (fit.len(most) - 2.0 * dot - gap).max(0.0);
    let galley = super::line(painter, room, LEAST_TEXT, fit.font(text_medium, size), 0.0, color, words);
    let total = vec2(2.0 * dot + gap + galley.size().x, galley.size().y);
    let rect = egui::Align2([align, Align::Center]).anchor_size(fit.pos(x, y), total);
    let center = pos2(rect.left() + dot, rect.center().y);
    crate::fit::pool(painter, center, vec2(dot, dot) * 2.6, color.gamma_multiply(0.45 * look().glow));
    painter.circle_filled(center, dot, color);
    painter.galley(pos2(rect.left() + 2.0 * dot + gap, rect.top()), galley, color);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_draw_and_measure() {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let fit = Fit::new(pos2(0.0, 0.0), 0.7);
            let painter = ui.painter().clone();
            let sign = Sign::new("Frostfall", pal::mint(), 66.0);
            assert!(sign.width(&painter, fit) > 130.0);
            sign.paint(&painter, fit, 10.0, 60.0, 360.0, 120.0, 50.0);
            let short = facts(&painter, fit, 0.0, 0.0, 600.0, 25.5, &[Fact::new("Version", "2.0.3")]);
            let long = facts(&painter, fit, 0.0, 0.0, 300.0, 25.5, &[Fact::new("Also puts files in", "Documents\\A very long folder name that has to wrap")]);
            assert!(short > 30.0 && long > short, "{short} {long}");
            let shown = state(&painter, fit, 100.0, 100.0, Align::Center, 25.5, pal::amber(), 300.0, "Update");
            assert!((shown.center().x - 70.0).abs() < 1.0);
            let care_buttons = [Care { glyph: Glyph::Repair, words: "Repair" }, Care { glyph: Glyph::Bin, words: "Uninstall" }];
            assert_eq!(care(ui, fit, fit.rect(0.0, 200.0, 600.0, 117.0), &care_buttons, true), None);
            for glyph in [Glyph::Folder, Glyph::Again, Glyph::Find, Glyph::Folded, Glyph::Unfolded] {
                glyph.paint(&painter, fit, pos2(20.0, 20.0), 31.0, pal::text());
            }
        });
        out.textures_delta.clear();
    }
}

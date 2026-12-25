//! The one button the drawn pages and the tables share: filled, outlined,
//! quiet or dashed, with words and pictures in a row and a small line under
//! them. Under the pointer it brightens, pressed it gives a little; words are
//! written smaller to fit, then cut short.

use crate::tip::Tip as _;
use std::sync::Arc;

use eframe::egui::{
    self, pos2, Color32, CursorIcon, FontId, Galley, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2,
};

use super::{line, outline, soft, Fit, LEAST_TEXT};
use crate::{
    look, mono_bold, pal,
    sticker::{self, Sticker},
    text_medium,
};

/// What a button holds, side by side: words (shown in capitals) or a sticker
/// this many units tall.
pub enum Part<'a> {
    Words(&'a str),
    Picture(Sticker, f32),
}

/// The small line under a button's words. It is also what the pointer says.
pub enum Under {
    /// A sentence, in DM Sans.
    Words(String),
    /// A sum, in DM Mono.
    Figures(String),
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Filled in this colour: the one call to action of a page.
    Lit(Color32),
    /// Outlined in this colour, its words too.
    Outline(Color32),
    /// A quiet outline in the line colour, its words in this one.
    Quiet(Color32),
    /// Dashed, not to be pressed: its line says why.
    Cant,
}

/// What `Fit::button` draws. Sizes are units. Start from `lit`, `outline`,
/// `quiet` or `cant` and change what differs.
pub struct Button<'a> {
    /// The accessible name.
    pub name: &'a str,
    pub parts: &'a [Part<'a>],
    pub under: Option<Under>,
    pub kind: Kind,
    pub size: f32,
    pub under_size: f32,
    /// The line's colour, when not the usual one.
    pub under_ink: Option<Color32>,
    pub spacing: f32,
    pub gap: f32,
    pub border: f32,
    pub radius: f32,
    /// An outline one that shines while it rests.
    pub glow: bool,
    /// Its words shine, and its edge a little.
    pub halo: bool,
    pub enabled: bool,
    /// Nothing about it moves (Windows' animations are off).
    pub still: bool,
}

impl<'a> Button<'a> {
    fn new(name: &'a str, parts: &'a [Part<'a>], kind: Kind, border: f32) -> Self {
        Button { name, parts, under: None, kind, size: 18.0, under_size: 16.0, under_ink: None, spacing: 0.12, gap: 14.0, border, radius: 14.0, glow: false, halo: false, enabled: true, still: false }
    }

    pub fn lit(name: &'a str, parts: &'a [Part<'a>]) -> Self {
        Button::new(name, parts, Kind::Lit(pal::coral()), 2.5)
    }

    pub fn outline(name: &'a str, parts: &'a [Part<'a>], color: Color32) -> Self {
        Button::new(name, parts, Kind::Outline(color), 1.5)
    }

    pub fn quiet(name: &'a str, parts: &'a [Part<'a>], color: Color32) -> Self {
        Button::new(name, parts, Kind::Quiet(color), 1.5)
    }

    pub fn cant(name: &'a str, parts: &'a [Part<'a>]) -> Self {
        Button::new(name, parts, Kind::Cant, 1.5)
    }
}

/// A part laid out: words, or a picture's size.
type Laid = (Option<Arc<Galley>>, Vec2);

impl Fit {
    /// A button filling `rect`.
    pub fn button(self, ui: &mut egui::Ui, rect: Rect, button: &Button) -> Response {
        let enabled = button.enabled && button.kind != Kind::Cant && ui.is_enabled();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let id = ui.scope_id().with(("fit-button", button.name));
        let response = ui.interact(rect, id, sense);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, button.name));
        let moves = !button.still && ui.style().animation_time > 0.0;
        let over = enabled && response.hovered();
        let hot = if moves { ui.ctx().animate_bool_with_time(id, over, 0.12) } else { f32::from(u8::from(over)) };
        let pressed = enabled && response.is_pointer_button_down_on();
        let rect = if moves && enabled { crate::feel::give(ui, &response, rect) } else { rect };

        let ink = self.face(ui.painter(), rect, button, enabled, hot, pressed);
        let cut = self.written(ui.painter(), rect, button, enabled, ink);
        if response.has_focus() {
            let ring = Stroke::new(1.5, look().accent_hover);
            ui.painter().rect_stroke(rect.expand(3.0), self.len(button.radius), ring, StrokeKind::Outside);
        }
        if let Some(Under::Words(words) | Under::Figures(words)) = &button.under {
            // Only what the button had no room to say.
            if cut {
                response.clone().tip(words);
            }
        }
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    /// The button without its words. Returns their colour.
    fn face(self, painter: &egui::Painter, rect: Rect, button: &Button, enabled: bool, hot: f32, pressed: bool) -> Color32 {
        let radius = self.len(button.radius);
        let alpha = if enabled { 1.0 } else { 0.4 };
        let shine = look().glow * alpha;
        let edge = self.len(button.border).max(1.0);
        match button.kind {
            Kind::Lit(fill) => {
                soft(painter, rect, radius, fill.gamma_multiply((0.53 + 0.27 * hot) * shine), self.len(22.0), false);
                painter.rect_filled(rect, radius, fill.gamma_multiply(alpha));
                if pressed {
                    painter.rect_filled(rect, radius, look().ground.gamma_multiply(0.18));
                }
                pal::on_fill()
            }
            Kind::Outline(color) | Kind::Quiet(color) => {
                let quiet = matches!(button.kind, Kind::Quiet(_));
                let line = if quiet && hot == 0.0 { look().line } else { color };
                let rest: f32 = if button.glow {
                    0.45
                } else if button.halo {
                    0.2
                } else {
                    0.0
                };
                let lit = rest.max(0.45 * hot);
                if lit > 0.0 {
                    soft(painter, rect, radius, color.gamma_multiply(lit * shine), self.len(22.0), false);
                }
                painter.rect_filled(rect, radius, look().ground);
                let fill = if pressed { 0.16 } else { 0.08 * hot };
                if fill > 0.0 {
                    painter.rect_filled(rect, radius, color.gamma_multiply(fill));
                }
                painter.rect_stroke(rect, radius, Stroke::new(edge, line.gamma_multiply(alpha)), StrokeKind::Inside);
                color.gamma_multiply(alpha)
            }
            Kind::Cant => {
                painter.rect_filled(rect, radius, look().ground);
                dashed(painter, rect.shrink(1.0), radius, edge, look().line);
                look().line
            }
        }
    }

    /// The words and pictures in a row, over the small line if there is one.
    /// Whether its second line was cut short.
    fn written(self, painter: &egui::Painter, rect: Rect, button: &Button, enabled: bool, ink: Color32) -> bool {
        // Words that fill a filled button to its edge look squeezed.
        let (margin, most) = if matches!(button.kind, Kind::Lit(_)) { (32.0, 0.14) } else { (16.0, 0.12) };
        let room = rect.width() - self.len(margin).min(rect.width() * most);
        let under_ink = button.under_ink.unwrap_or(match button.kind {
            Kind::Lit(_) => ink,
            _ => pal::muted(),
        });
        let under_ink = if enabled || matches!(button.kind, Kind::Cant | Kind::Lit(_)) { under_ink } else { under_ink.gamma_multiply(0.4) };
        // `squeeze` makes both smaller on a low button.
        let lay = |squeeze: f32| {
            let size = (self.size(button.size) * squeeze * 2.0).floor() / 2.0;
            let gap = self.len(button.gap) * squeeze;
            let (parts, wide) = self.row(painter, button, size.max(LEAST_TEXT), gap, squeeze, ink, room);
            let under = button.under.as_ref().map(|under| {
                let (words, of, units): (_, fn(f32) -> FontId, f32) = match under {
                    Under::Words(w) => (w, text_medium, button.under_size),
                    Under::Figures(w) => (w, mono_bold, button.under_size - 1.5),
                };
                let size = (self.size(units) * squeeze * 2.0).floor() / 2.0;
                line(painter, room, LEAST_TEXT, of(size.max(LEAST_TEXT)), 0.0, under_ink, words)
            });
            let tall = parts.iter().map(|p| p.1.y).fold(0.0, f32::max);
            let below = under.as_ref().map_or(0.0, |g| g.size().y + self.len(4.0) * squeeze);
            (parts, wide, under, tall, below, gap)
        };
        let mut laid = lay(1.0);
        let squeeze = (rect.height() - 6.0) / (laid.3 + laid.4);
        if squeeze < 1.0 {
            laid = lay(squeeze.max(0.1));
        }
        let (parts, wide, under, tall, below, gap) = laid;

        let top = rect.center().y - (tall + below) / 2.0;
        let mut x = rect.center().x - wide / 2.0;
        for ((galley, size), part) in parts.into_iter().zip(button.parts) {
            let at = Rect::from_min_size(pos2(x, top + (tall - size.y) / 2.0), size);
            match (galley, part) {
                (Some(galley), _) => {
                    if button.halo && enabled && !matches!(button.kind, Kind::Lit(_)) {
                        crate::paint::glow_galley(painter, at.min, &galley, ink);
                    }
                    painter.galley(at.min, galley, ink);
                }
                (None, Part::Picture(what, _)) => {
                    let alpha = if enabled { 1.0 } else { 0.4 };
                    if matches!(button.kind, Kind::Lit(fill) if fill == pal::coral()) {
                        sticker::on_coral(painter, at, *what, alpha);
                    }
                    sticker::paint_in(painter, at, *what, crate::sprite::Pose { alpha, ..Default::default() });
                }
                _ => {}
            }
            x += size.x + gap;
        }
        let cut = under.as_ref().is_some_and(|g| g.elided);
        if let Some(galley) = under {
            let at = pos2(rect.center().x - galley.size().x / 2.0, top + tall + below - galley.size().y);
            painter.galley(at, galley, under_ink);
        }
        cut
    }

    /// The row laid out no wider than `room`: everything smaller, and then the
    /// longest words cut. Returns the parts and the row's width.
    #[allow(clippy::too_many_arguments)]
    fn row(self, painter: &egui::Painter, button: &Button, size: f32, gap: f32, squeeze: f32, ink: Color32, room: f32) -> (Vec<Laid>, f32) {
        let words = |room: f32, size: f32, words: &str| line(painter, room, size, mono_bold(size), button.spacing, ink, &words.to_uppercase());
        let lay = |shrink: f32| {
            let size = ((size * shrink * 2.0).floor() / 2.0).max(LEAST_TEXT);
            let parts: Vec<Laid> = button
                .parts
                .iter()
                .map(|part| match part {
                    Part::Words(w) => {
                        let galley = words(f32::INFINITY, size, w);
                        let size = galley.size();
                        (Some(galley), size)
                    }
                    Part::Picture(what, tall) => (None, what.size() * (self.len(*tall) * squeeze * shrink / what.size().y)),
                })
                .collect();
            let wide = parts.iter().map(|p| p.1.x).sum::<f32>() + gap * (parts.len().max(1) - 1) as f32;
            (parts, wide, size)
        };
        let (mut parts, mut wide, mut size) = lay(1.0);
        if wide > room {
            (parts, wide, size) = lay(room / wide);
        }
        if wide > room {
            let longest = (0..parts.len()).filter(|i| parts[*i].0.is_some()).max_by(|a, b| parts[*a].1.x.total_cmp(&parts[*b].1.x));
            if let Some((i, Part::Words(w))) = longest.map(|i| (i, &button.parts[i])) {
                let left = (parts[i].1.x - (wide - room)).max(0.0);
                let galley = words(left, size, w);
                wide -= parts[i].1.x - galley.size().x;
                parts[i] = (Some(galley.clone()), galley.size());
            }
        }
        (parts, wide)
    }
}

/// A rounded rectangle's edge, dashed: what can't be had yet.
pub fn dashed(painter: &egui::Painter, rect: Rect, radius: f32, width: f32, color: Color32) {
    let mut points = outline(rect, radius);
    points.push(points[0]);
    painter.extend(Shape::dashed_line(&points, Stroke::new(width, color), 8.0, 6.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    /// Words too long for a button are written smaller and then cut: nothing
    /// is drawn outside it, however small it is.
    #[test]
    fn long_words_stay_inside_every_kind() {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let fit = Fit::new(pos2(0.0, 0.0), 1.0);
            let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(90.0, 34.0));
            let parts = [Part::Words("Send Bartholomew Snowdrop over"), Part::Words("1,000")];
            for mut button in [Button::lit("a", &parts), Button::outline("b", &parts, pal::mint()), Button::quiet("c", &parts, pal::text()), Button::cant("d", &parts)] {
                button.under = Some(Under::Words("A very long line about why this cannot be pressed now".into()));
                let response = fit.button(ui, rect, &button);
                assert!(!response.clicked());
            }
        });
        out.textures_delta.clear();
        let inside = Rect::from_min_size(pos2(100.0, 100.0), vec2(90.0, 34.0)).expand(1.0);
        for shape in &out.shapes {
            if let Shape::Text(t) = &shape.shape {
                let ink = shape.shape.visual_bounding_rect();
                assert!(ink.left() >= inside.left() && ink.right() <= inside.right(), "{:?} at {ink:?}", t.galley.text());
            }
        }
    }
}

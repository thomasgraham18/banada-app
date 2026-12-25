//! The page's small pieces: the buy key, the progress line, the hairline.

use banada_ui::{
    self as kit,
    fit::Fit,
    mono_bold,
    sticker::{self, Sticker},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Painter, Rect, Sense, Stroke, StrokeKind};

use crate::shell::games::full_table::keys::{Key, Lit};

/// The line between two rows.
pub(super) fn hair() -> Color32 {
    kit::look().line.gamma_multiply(0.42)
}

pub(super) fn rule(painter: &Painter, fit: Fit, x0: f32, x1: f32, y: f32) {
    painter.hline(fit.pos(x0, y).x..=fit.pos(x1, y).x, fit.pos(x0, y).y, Stroke::new(1.0, hair()));
}

/// A thin line `full` of the way, in `rect` (units).
pub(super) fn thin(painter: &Painter, fit: Fit, x: f32, y: f32, width: f32, full: f32, color: Color32) {
    let rect = fit.rect(x, y, width.max(0.0), 5.0);
    let round = rect.height() / 2.0;
    painter.rect_filled(rect, round, kit::look().line_soft);
    let done = rect.width() * full.clamp(0.0, 1.0);
    if done > 0.0 {
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(done.max(rect.height()), rect.height())), round, color);
    }
}

/// The fill of what is chosen.
pub(super) fn chosen() -> Color32 {
    kit::look().selected.lerp_to_gamma(kit::accent(), 0.1)
}

/// The small spaced capitals that name a part.
pub(super) fn label(painter: &Painter, fit: Fit, x: f32, y: f32, align: Align, color: Color32, words: &str) -> Rect {
    fit.words(painter, x, y, align, mono_bold, 13.0, 0.09, color, 0.0, &words.to_uppercase())
}

/// A key that pays: a shell before its price, and under it how long until it
/// can be paid. Its letter stands in a box outside the top left corner.
pub(super) struct Price<'a> {
    /// For screen readers and tests.
    pub name: &'a str,
    /// The amount, after a shell; or a word of its own (`shell` false).
    pub face: &'a str,
    pub shell: bool,
    pub under: Option<&'a str>,
    pub letter: &'a str,
    pub color: Color32,
    pub can: bool,
    pub lit: bool,
    /// How far into a shake, 0 to 1.
    pub shake: Option<f32>,
}

impl Price<'_> {
    /// `rect` in units. True: clicked, whether it can be paid or not.
    pub fn show(&self, ui: &mut egui::Ui, fit: Fit, rect: Rect) -> bool {
        let area = fit.rect(rect.left(), rect.top(), rect.width(), rect.height());
        let shift = self.shake.map_or(0.0, |t| (t * std::f32::consts::TAU).sin() * fit.len(4.0) * (1.0 - t));
        let area = area.translate(vec2(shift, 0.0));
        let id = ui.scope_id().with(("buy", self.name));
        let response = ui.interact(area, id, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, self.can, self.name));
        let response = if self.can { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
        let ground = kit::look().ground;
        let cap = [kit::look().field, kit::look().selected];
        let dead = ground.lerp_to_gamma(kit::look().line, 0.55);
        let key = Key {
            rect: area,
            round: fit.len(13.0),
            depth: fit.len(5.0),
            edge: fit.len(2.0).max(1.0),
            color: self.color,
            lit: if self.lit { Lit::Comes } else { Lit::None },
            enabled: self.can,
            dead: Some(dead),
            fill: cap,
        };
        let shown = key.paint(ui, fit.k, &response, id.with("lit"));
        let painter = ui.painter();
        let ink = if self.can { self.color } else { kit::pal::muted() };
        // Centred on the cap as it sinks.
        let inner = Fit::new(shown.min, fit.k);
        let (w, h) = (rect.width(), rect.height());
        let under = self.under.filter(|_| !self.can);
        let y = if under.is_some() { h / 2.0 - 9.0 } else { h / 2.0 };
        let size = if self.face.len() > 9 { 14.0 } else { 15.0 };
        let shell = if self.shell { 26.0 } else { 0.0 };
        let galley = kit::fit::line(painter, inner.len(w - 12.0 - shell), kit::fit::LEAST_TEXT, inner.font(mono_bold, size), 0.0, ink, self.face);
        let wide = galley.size().x + inner.len(shell);
        let left = shown.center().x - wide / 2.0;
        let middle = inner.pos(0.0, y).y;
        if self.shell {
            let picture = Rect::from_center_size(pos2(left + inner.len(10.0), middle), inner.vec(20.0, 17.0));
            let alpha = if self.can { 1.0 } else { 0.6 };
            sticker::paint_in(painter, sticker::fitted(picture, Sticker::Shell, 0.5), Sticker::Shell, kit::sprite::Pose { alpha, ..Default::default() });
        }
        painter.galley(pos2(left + inner.len(shell), middle - galley.size().y / 2.0), galley, ink);
        if let Some(words) = under {
            let color = if self.can { kit::pal::text_body() } else { kit::pal::muted() };
            inner.words(painter, w / 2.0, h / 2.0 + 10.0, Align::Center, kit::text_medium, 13.0, 0.0, color, w - 8.0, words);
        }
        letter(painter, fit, area.min, self.letter, ink, ground);
        response.clicked()
    }
}

/// A key's letter in its tiny box, over the corner at `corner`.
fn letter(painter: &Painter, fit: Fit, corner: egui::Pos2, words: &str, color: Color32, fill: Color32) {
    let galley = painter.layout_no_wrap(words.to_owned(), fit.font(mono_bold, 10.0), color);
    let tall = fit.len(14.0).max(galley.size().y);
    let size = vec2(tall.max(galley.size().x + fit.len(4.0)), tall);
    let area = Rect::from_min_size(corner - vec2(fit.len(7.0), fit.len(7.0)), size);
    painter.rect(area, fit.len(4.0), fill, Stroke::new(1.0, color), StrokeKind::Inside);
    painter.galley(area.center() - galley.size() / 2.0, galley, color);
}

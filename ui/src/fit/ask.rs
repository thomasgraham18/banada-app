//! The one question a drawn page asks: a card over the page with a title, what
//! it is about and its answers.

use eframe::egui::{self, pos2, vec2, Color32, Margin, Rect, Stroke};

use super::{soft, Button, Part};
use crate::{look, pal, spaced_job, text, text_strong};

/// An answer on the card; a `lit` one is the call to action.
pub struct Answer<'a> {
    pub words: &'a str,
    pub lit: bool,
}

/// What was done with the question this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    Nothing,
    /// The answer pressed, by its place in the list.
    Pressed(usize),
    /// Escape.
    Left,
}

/// The card's own frame, for a question with more to it than words.
pub fn card(fit: super::Fit) -> egui::Frame {
    egui::Frame::new()
        .fill(look().surface)
        .stroke(Stroke::new(fit.len(3.0).max(1.0), crate::accent()))
        .corner_radius(fit.len(33.0).min(255.0) as u8)
        .inner_margin(Margin::symmetric(fit.len(51.0).min(127.0) as i8, fit.len(45.0).min(127.0) as i8))
}

/// Ask over the whole page. `fit` gives the page's scale.
pub fn ask(ctx: &egui::Context, fit: super::Fit, title: &str, body: &[&str], answers: &[Answer], enabled: bool) -> Asked {
    let accent = crate::accent();
    let frame = card(fit);
    let mut asked = Asked::Nothing;
    let modal = egui::Modal::new(egui::Id::unique("page-question")).frame(frame).show(ctx, |ui| {
        let width = fit.len(920.0).min(ctx.content_rect().width() - fit.len(160.0));
        ui.set_width(width);
        let mut top = ui.cursor().min.y;
        let left = ui.cursor().min.x;
        let lay = |ui: &egui::Ui, words: &str, font, color: Color32| {
            let mut job = spaced_job(words, font, color, 0.0);
            job.wrap.max_width = width;
            job.wrap.max_rows = usize::MAX;
            ui.painter().layout_job(job)
        };
        let heading = lay(ui, title, fit.font(text_strong, 40.0), pal::text());
        ui.painter().galley(pos2(left, top), heading.clone(), pal::text());
        top += heading.size().y + fit.len(24.0);
        for words in body.iter().filter(|w| !w.is_empty()) {
            let galley = lay(ui, words, fit.font(text, 25.5), pal::text_body());
            ui.painter().galley(pos2(left, top), galley.clone(), pal::text_body());
            top += galley.size().y + fit.len(12.0);
        }
        top += fit.len(24.0);
        // The answers side by side, on more rows when they don't fit.
        let (high, gap) = (fit.len(87.0).max(30.0), fit.len(21.0));
        let mut x = left;
        for (i, answer) in answers.iter().enumerate() {
            let parts = [Part::Words(answer.words)];
            let mut button = if answer.lit { Button::lit(answer.words, &parts) } else { Button::outline(answer.words, &parts, accent) };
            (button.size, button.enabled) = (if answer.lit { 28.5 } else { 25.5 }, enabled);
            let words = ui.painter().layout_job(spaced_job(&answer.words.to_uppercase(), fit.font(crate::mono_bold, button.size), pal::text(), button.spacing));
            let wide = (words.size().x + fit.len(70.0)).min(width);
            if x > left && x + wide > left + width {
                (x, top) = (left, top + high + gap);
            }
            if fit.button(ui, Rect::from_min_size(pos2(x, top), vec2(wide, high)), &button).clicked() {
                asked = Asked::Pressed(i);
            }
            x += wide + gap;
        }
        ui.allocate_rect(Rect::from_min_max(ui.cursor().min, pos2(left + width, top + high)), egui::Sense::hover());
    });
    soft(&ctx.layer_painter(modal.response.layer_id), modal.response.rect, fit.len(33.0), accent.gamma_multiply(0.3 * look().glow), fit.len(45.0), false);
    if asked == Asked::Nothing && enabled && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        asked = Asked::Left;
    }
    asked
}

//! The short movements: a hop, a shake, a flash, a number that floats away.

use eframe::egui::{self, vec2, Align2, Color32, Pos2};

use super::deals::Buy;
use crate::games::bricks::Crew;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Moment {
    /// What was bought hops.
    Hop(Buy),
    /// A key that can't be paid.
    Shake(Buy),
    /// A kind of crew doubled.
    Double(Crew),
    /// Mr. Walrus's page was signed.
    Stamp,
    /// The income went up.
    Rate,
}

impl Moment {
    fn lasts(self) -> f64 {
        match self {
            Moment::Hop(_) => 0.42,
            Moment::Shake(_) => 0.25,
            Moment::Double(_) => 0.9,
            Moment::Stamp => 1.5,
            Moment::Rate => 0.45,
        }
    }
}

/// How long a number floats.
const FLOAT: f64 = 1.1;

struct Float {
    at: Pos2,
    words: String,
    color: Color32,
    size: f32,
    since: f64,
}

#[derive(Default)]
pub(super) struct Moments {
    now: f64,
    moves: bool,
    going: Vec<(Moment, f64)>,
    floats: Vec<Float>,
}

impl Moments {
    pub fn tick(&mut self, now: f64, moves: bool) {
        (self.now, self.moves) = (now, moves);
        self.going.retain(|(m, since)| now - since < m.lasts());
        self.floats.retain(|f| now - f.since < FLOAT);
    }

    pub fn start(&mut self, moment: Moment) {
        self.going.retain(|(m, _)| *m != moment);
        self.going.push((moment, self.now));
    }

    /// How far into `moment`, 0 to 1. `None`: it isn't on, or nothing moves.
    pub fn of(&self, moment: Moment) -> Option<f32> {
        let since = self.going.iter().find(|(m, _)| *m == moment)?.1;
        self.moves.then(|| (((self.now - since) / moment.lasts()) as f32).clamp(0.0, 1.0))
    }

    /// `words` rising from `at` (points), `size` points high.
    pub fn float(&mut self, at: Pos2, words: String, color: Color32, size: f32) {
        self.floats.push(Float { at, words, color, size, since: self.now });
    }

    /// Over everything on the page.
    pub fn paint(&self, ui: &egui::Ui) {
        for f in &self.floats {
            let t = (((self.now - f.since) / FLOAT) as f32).clamp(0.0, 1.0);
            let alpha = (t / 0.2).min((1.0 - t) / 0.3).clamp(0.0, 1.0);
            let rise = if self.moves { f.size * (0.33 - 1.8 * t) } else { 0.0 };
            let at = f.at + vec2(0.0, rise);
            let font = banada_ui::mono_bold(f.size);
            let ground = banada_ui::look().ground.gamma_multiply(alpha);
            for off in [vec2(-2.0, 0.0), vec2(2.0, 0.0), vec2(0.0, -2.0), vec2(0.0, 2.0)] {
                ui.painter().text(at + off, Align2::CENTER_CENTER, &f.words, font.clone(), ground);
            }
            ui.painter().text(at, Align2::CENTER_CENTER, &f.words, font, f.color.gamma_multiply(alpha));
        }
        if !self.floats.is_empty() || !self.going.is_empty() {
            ui.ctx().request_repaint();
        }
    }

    pub fn clear(&mut self) {
        self.going.clear();
        self.floats.clear();
    }
}

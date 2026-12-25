//! The lesson's Fold, Check or Call and Raise, with what each does. It only
//! knows the `TableView` and the player's `Mine`.

use banada_core::holdem::{Mine, Move, TableView};

use super::{
    super::{
        tabletop::{self as tt, action_button, Action},
        *,
    },
    words,
};

#[derive(Default)]
pub struct Controls {
    /// The raise the slider stands at.
    raise: u32,
    /// The decision it was set for: (hand, step).
    seen: (u32, u32),
}

/// A button in `rect` (units) with the sizes of its name and line, big and
/// small.
pub fn press(ui: &mut egui::Ui, stage: &tt::Stage, rect: [f32; 4], mut action: Action, big: (f32, f32), small: (f32, f32), moves: bool) -> bool {
    (action.big, action.small) = (big, small);
    let [x, y, w, h] = rect;
    action_button(ui, stage, stage.area(x, y, w, h), &action, moves)
}

impl Controls {
    /// Fold, Check or Call and Raise alone. `lesson`: how brightly each is
    /// drawn there, where they say what they do also when not to be pressed.
    #[allow(clippy::too_many_arguments)]
    pub fn buttons(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, view: &TableView, mine: &Mine, ready: bool, lesson: Option<[f32; 3]>, moves: bool) -> Option<Move> {
        let legal = mine.legal.filter(|_| ready || lesson.is_some()).unwrap_or_default();
        if self.seen != (view.hand, view.step) {
            self.seen = (view.hand, view.step);
            self.raise = mine.legal.and_then(|l| l.raise).map_or(0, |r| r.0);
        }
        if let Some((low, high)) = legal.raise {
            self.raise = self.raise.clamp(low, high);
        }
        let stack = view.seats.get(mine.seat).map_or(0, |s| s.stack);
        let [fold, middle, raise] = words::moves(&legal, stack, self.raise);
        let mv = match legal.call {
            Some(_) => Move::Call,
            None => Move::Check,
        };
        let mut chosen = None;
        for (i, (button, mv)) in [(&fold, Move::Fold), (&middle, mv), (&raise, Move::Raise { to: self.raise })].into_iter().enumerate() {
            let color = [kit::pal::coral(), kit::pal::mint(), kit::pal::amber()][i];
            let shown = button.face.clone();
            let mut action = Action::new(&button.name, &button.line, color).shows(&shown);
            // Not the player's turn: quiet, rather than dashed with no reason.
            let turn = ready && mine.legal.is_some();
            // The moves that count now are the only things that glow.
            action.heavy = turn && lesson.is_none_or(|light| light[i] >= 1.0);
            if !button.can && turn {
                action = action.cant(&button.line);
            }
            if !turn && lesson.is_none() {
                action.line = "";
            }
            let rect = if stage.small {
                [stage.cx() - 334.0 + i as f32 * 226.0, 492.0, 216.0, 60.0]
            } else {
                [stage.cx() - 420.0 + i as f32 * 284.0, 746.0, 272.0, 72.0]
            };
            // The lesson dims them itself, not egui's way.
            let (faded, opacity) = (ui.visuals().disabled_alpha, ui.opacity());
            if let Some(light) = lesson {
                ui.visuals_mut().disabled_alpha = 1.0;
                ui.multiply_opacity(light[i]);
            }
            ui.add_enabled_ui(turn, |ui| {
                if press(ui, stage, rect, action, (24.0, 15.0), (19.0, 13.0), moves) {
                    chosen = Some(mv);
                }
            });
            ui.visuals_mut().disabled_alpha = faded;
            ui.set_opacity(opacity);
        }
        chosen
    }
}

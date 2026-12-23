//! The bottom right of the table, for both kinds of game: Fold, Check or Call
//! and Raise with what each does, the raise's slider and shortcuts, and what
//! stands there between hands. It only knows the `TableView` and the player's
//! `Mine`.

use banada_core::holdem::{Mine, Move, Shown, TableView};
use eframe::egui::UiBuilder;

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

/// The raise that adds `percent` of the pot, once the call is in.
fn pot_raise(view: &TableView, call: u32, percent: u32, (low, high): (u32, u32)) -> u32 {
    let pot = view.pots.iter().sum::<u32>() + call;
    (view.bet + pot * percent / 100).clamp(low, high)
}

/// Where the moves stand: left, top and width, in the stage's units.
pub fn area(stage: &tt::Stage) -> (f32, f32, f32) {
    if stage.small {
        (276.0, 424.0, 408.0)
    } else {
        // The buddy, the chips and the two cards have the left of it.
        let left = stage.cx() - stage.span() / 2.0 + 440.0;
        (left, 744.0, stage.span() - 440.0)
    }
}

/// A button in `rect` (units) with the sizes of its name and line, big and
/// small.
pub fn press(ui: &mut egui::Ui, stage: &tt::Stage, rect: [f32; 4], mut action: Action, big: (f32, f32), small: (f32, f32), moves: bool) -> bool {
    (action.big, action.small) = (big, small);
    let [x, y, w, h] = rect;
    action_button(ui, stage, stage.area(x, y, w, h), &action, moves)
}

/// The page's one call to action, where "Next hand" stands.
pub fn call_to_action(ui: &mut egui::Ui, stage: &tt::Stage, name: &str, line: &str, enabled: bool, moves: bool) -> bool {
    let (x, _, w) = area(stage);
    let rect = if stage.small { [x + 40.0, 436.0, w - 40.0, 92.0] } else { [x + w - 430.0, 752.0, 430.0, 112.0] };
    let color = if enabled { kit::pal::coral() } else { kit::pal::muted() };
    let mut action = Action::new(name, line, color).lit();
    if !enabled {
        action.state = tt::State::Outline;
    }
    let mut pressed = false;
    ui.add_enabled_ui(enabled, |ui| pressed = press(ui, stage, rect, action, (38.0, 20.0), (28.0, 15.0), moves));
    pressed
}

/// "Show left", "Show right", "Show both": the cards picked, if one was.
pub fn shows(ui: &mut egui::Ui, stage: &tt::Stage, shown: u8, enabled: bool, moves: bool) -> Option<u8> {
    let (x, y, w) = area(stage);
    let mut picked = None;
    let all = [("Show left", Shown::FIRST), ("Show right", Shown::SECOND), ("Show both", Shown::FIRST | Shown::SECOND)];
    for (i, (label, bits)) in all.into_iter().enumerate() {
        let rect = if stage.small { [x + i as f32 * 139.0, 548.0, 130.0, 44.0] } else { [x, y + 6.0 + i as f32 * 40.0, (w - 460.0).min(300.0), 34.0] };
        ui.add_enabled_ui(enabled && shown & bits != bits, |ui| {
            if press(ui, stage, rect, Action::new(label, "", kit::pal::cyan()), (15.0, 13.0), (13.0, 12.0), moves) {
                picked = Some(bits);
            }
        });
    }
    picked
}

/// A sentence where the moves stand, `top` units down from their top.
pub fn line(ui: &egui::Ui, stage: &tt::Stage, top: f32, line: &str, color: Color32) {
    if line.is_empty() {
        return;
    }
    let (x, y, w) = area(stage);
    let at = stage.at(x + w / 2.0, y + top);
    let style = tt::Type::body(stage, stage.pick(20.0, 16.0));
    let rect = tt::paragraph(ui.painter(), at, Align2::CENTER_TOP, stage.len(w), 3, line, &style, color);
    tt::named(ui, rect, line);
}

/// A sentence beside the call to action (under it where the stage is
/// narrow).
pub fn beside(ui: &egui::Ui, stage: &tt::Stage, sentence: &str) {
    let (x, y, w) = area(stage);
    let (at, align, room) = if stage.small {
        (stage.at(x + w / 2.0, 540.0), Align2::CENTER_TOP, w)
    } else {
        (stage.at(x + 10.0, y + 64.0), Align2::LEFT_CENTER, w - 460.0)
    };
    let style = tt::Type::body(stage, stage.pick(20.0, 15.0));
    let rect = tt::paragraph(ui.painter(), at, align, stage.len(room), 5, sentence, &style, kit::pal::text());
    tt::named(ui, rect, sentence);
}

impl Controls {
    /// The moves and the raise. `ready`: it is the player's turn and
    /// everything is on screen; otherwise they stand there, not to be pressed.
    pub fn moves(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, view: &TableView, mine: &Mine, ready: bool, moves: bool) -> Option<Move> {
        let legal = mine.legal.filter(|_| ready).unwrap_or_default();
        if self.seen != (view.hand, view.step) {
            self.seen = (view.hand, view.step);
            self.raise = mine.legal.and_then(|l| l.raise).map_or(0, |r| r.0);
        }
        if let Some((low, high)) = legal.raise {
            self.raise = self.raise.clamp(low, high);
        }
        let stack = view.seats.get(mine.seat).map_or(0, |s| s.stack);
        let (x, y, w) = area(stage);
        let [fold, middle, raise] = words::moves(&legal, stack, self.raise);
        let rects = if stage.small {
            [[x, y, 126.0, 78.0], [x + 136.0, y, 126.0, 78.0], [x + 272.0, y, 136.0, 78.0]]
        } else {
            let b = (w - 32.0) / 3.0;
            [0.0, 1.0, 2.0].map(|i| [x + i * (b + 16.0), y, b, 72.0])
        };
        // A narrow big stage: smaller letters.
        let narrow = w < 780.0;
        let mv = match legal.call {
            Some(_) => Move::Call,
            None => Move::Check,
        };
        let mut chosen = None;
        for (i, (button, mv)) in [(&fold, Move::Fold), (&middle, mv), (&raise, Move::Raise { to: self.raise })].into_iter().enumerate() {
            let color = [kit::pal::coral(), kit::pal::mint(), kit::pal::amber()][i];
            let shown = button.face.clone();
            let mut action = Action::new(&button.name, &button.line, color).shows(&shown);
            action.heavy = i == 1;
            // Not the player's turn: quiet, rather than dashed with no reason.
            let turn = ready && mine.legal.is_some();
            if !button.can && turn {
                action = action.cant(&button.line);
            }
            if !turn {
                action.line = "";
            }
            ui.add_enabled_ui(turn, |ui| {
                if press(ui, stage, rects[i], action, (if narrow { 22.0 } else { 26.0 }, 15.0), (18.0, 13.0), moves) {
                    chosen = Some(mv);
                }
            });
        }
        self.raising(ui, stage, view, &legal, moves);
        chosen
    }

    /// Minus, the slider, plus, and Half pot, Pot and All in with what they
    /// come to.
    fn raising(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, view: &TableView, legal: &banada_core::holdem::Legal, moves: bool) {
        let (x, _, w) = area(stage);
        let range = legal.raise;
        let (low, high) = range.unwrap_or((0, 0));
        let step = view.blinds.1.max(1);
        let call = legal.call.unwrap_or(0);
        let (minus, track, plus, presets) = if stage.small {
            let y = 518.0;
            let presets = [0.0, 1.0, 2.0].map(|i| [x + i * 139.0, 566.0, 130.0, 40.0]);
            ([x, y, 36.0, 36.0], [x + 48.0, y, w - 96.0, 36.0], [x + w - 36.0, y, 36.0, 36.0], presets)
        } else {
            // The slider takes what the three shortcuts leave: they are
            // whole with five-digit amounts.
            let (y, gap) = (828.0, 8.0);
            let each = (w * 0.23).max(160.0);
            let from = x + w - 3.0 * each - 2.0 * gap;
            let presets = [0.0, 1.0, 2.0].map(|i| [from + i * (each + gap), y, each, 44.0]);
            let track_wide = from - x - 2.0 * (38.0 + gap) - 12.0;
            ([x, y, 38.0, 44.0], [x + 38.0 + gap, y, track_wide, 44.0], [from - 12.0 - 38.0, y, 38.0, 44.0], presets)
        };
        let can = range.is_some() && low < high;
        for (rect, name, face, by) in [(minus, "Raise less", "-", -1i64), (plus, "Raise more", "+", 1)] {
            ui.add_enabled_ui(can, |ui| {
                let action = Action::new(name, "", kit::pal::amber()).shows(face);
                if press(ui, stage, rect, action, (24.0, 13.0), (18.0, 12.0), moves) {
                    self.raise = u32::try_from((i64::from(self.raise) + by * i64::from(step)).max(0)).unwrap_or(high).clamp(low, high);
                    ui.ctx().request_repaint();
                }
            });
        }
        // The slider: a line with a ring on it.
        let rect = stage.area(track[0], track[1], track[2], track[3]);
        let sense = if can { Sense::click_and_drag() } else { Sense::hover() };
        let response = ui.interact(rect, ui.scope_id().with("raise-slider"), sense);
        response.widget_info(|| egui::WidgetInfo::slider(can, f64::from(self.raise), "Raise to"));
        let radius = stage.len(stage.pick(12.0, 9.5)).max(7.0);
        let (left, right) = (rect.left() + radius, rect.right() - radius);
        if can {
            if let Some(at) = response.interact_pointer_pos() {
                let part = ((at.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
                self.raise = low + (part * (high - low) as f32).round() as u32;
                ui.ctx().request_repaint();
            }
            if response.has_focus() {
                let keys = ui.input(|i| i64::from(i.key_pressed(egui::Key::ArrowRight)) - i64::from(i.key_pressed(egui::Key::ArrowLeft)));
                if keys != 0 {
                    self.raise = u32::try_from((i64::from(self.raise) + keys * i64::from(step)).max(0)).unwrap_or(high).clamp(low, high);
                }
            }
        }
        let part = if can { (self.raise - low) as f32 / (high - low) as f32 } else { 0.0 };
        let painter = ui.painter();
        painter.line_segment([pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)], Stroke::new(stage.len(4.0).max(2.0), kit::look().line));
        let knob = pos2(egui::lerp(left..=right, part), rect.center().y);
        let color = if can { kit::pal::amber() } else { kit::pal::muted() };
        painter.circle_filled(knob, radius, kit::look().ground);
        kit::paint::neon_circle(painter, knob, radius, stage.len(3.0).max(2.0), color);
        if response.has_focus() {
            painter.circle_stroke(knob, radius + 3.0, Stroke::new(1.5, kit::look().accent_hover));
        }
        // Their own scope: "All in" may be the raise's name too.
        let mut scope = ui.new_child(UiBuilder::new().id_salt("holdem-presets").max_rect(ui.max_rect()));
        let shortcuts = [
            ("Half pot", range.map(|r| pot_raise(view, call, 50, r))),
            ("Pot", range.map(|r| pot_raise(view, call, 100, r))),
            ("All in", range.map(|r| r.1)),
        ];
        for (i, (name, to)) in shortcuts.into_iter().enumerate() {
            let face = to.map_or_else(|| name.to_owned(), |to| format!("{name} {}", thousands(to)));
            let color = if i == 2 { kit::pal::coral() } else { kit::pal::amber() };
            scope.add_enabled_ui(to.is_some(), |ui| {
                let action = Action::new(name, "", color).shows(&face);
                if press(ui, stage, presets[i], action, (if w < 780.0 { 14.0 } else { 16.0 }, 13.0), (13.0, 12.0), moves) {
                    self.raise = to.unwrap_or(self.raise);
                    ui.ctx().request_repaint();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortcuts_stay_in_bounds() {
        let view = TableView { hand: 1, step: 0, street: banada_core::holdem::Street::Flop, button: 0, blinds: (10, 20), level: 0, board: vec![], pots: vec![100], bet: 40, turn: Some(0), seats: vec![], end: None };
        assert_eq!(pot_raise(&view, 40, 100, (80, 1000)), 180);
        assert_eq!(pot_raise(&view, 40, 50, (80, 1000)), 110);
        assert_eq!(pot_raise(&view, 40, 100, (80, 120)), 120);
    }
}

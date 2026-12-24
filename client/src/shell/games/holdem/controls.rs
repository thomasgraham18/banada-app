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

/// A button in `rect` (units) with the sizes of its name and line, big and
/// small.
pub fn press(
    ui: &mut egui::Ui,
    stage: &tt::Stage,
    rect: [f32; 4],
    mut action: Action,
    big: (f32, f32),
    small: (f32, f32),
    moves: bool,
) -> bool {
    (action.big, action.small) = (big, small);
    let [x, y, w, h] = rect;
    action_button(ui, stage, stage.area(x, y, w, h), &action, moves)
}

/// The page's one call to action, where the moves stand. `dx`: its left
/// edge from the middle on a big stage and on a small one, and its width.
pub fn call_to_action(
    ui: &mut egui::Ui,
    stage: &tt::Stage,
    at: [(f32, f32); 2],
    name: &str,
    line: &str,
    enabled: bool,
    moves: bool,
) -> bool {
    let (dx, w) = stage.pick(at[0], at[1]);
    let rect = [
        stage.cx() + dx,
        stage.pick(746.0, 494.0),
        w,
        stage.pick(84.0, 62.0),
    ];
    let color = if enabled {
        kit::pal::coral()
    } else {
        kit::pal::muted()
    };
    let mut action = Action::new(name, line, color).lit();
    if !enabled {
        action.state = tt::State::Outline;
    }
    let mut pressed = false;
    ui.add_enabled_ui(enabled, |ui| {
        pressed = press(ui, stage, rect, action, (30.0, 16.0), (24.0, 13.0), moves)
    });
    pressed
}

/// Where the call to action stands when it is the only button.
pub const MIDDLE: [(f32, f32); 2] = [(-160.0, 320.0), (-140.0, 280.0)];

/// "Show left", "Show right", "Show both": the cards picked, if one was.
pub fn shows(
    ui: &mut egui::Ui,
    stage: &tt::Stage,
    shown: u8,
    enabled: bool,
    moves: bool,
) -> Option<u8> {
    let mut picked = None;
    let all = [
        ("Show left", Shown::FIRST),
        ("Show right", Shown::SECOND),
        ("Show both", Shown::FIRST | Shown::SECOND),
    ];
    for (i, (label, bits)) in all.into_iter().enumerate() {
        let rect = [
            stage.cx() - 222.0 + i as f32 * 152.0,
            stage.pick(842.0, 566.0),
            140.0,
            stage.pick(38.0, 32.0),
        ];
        ui.add_enabled_ui(enabled && shown & bits != bits, |ui| {
            if press(
                ui,
                stage,
                rect,
                Action::new(label, "", kit::pal::cyan()),
                (13.0, 13.0),
                (12.0, 12.0),
                moves,
            ) {
                picked = Some(bits);
            }
        });
    }
    picked
}

/// A sentence where the moves stand, its top at `y` units (big, small).
pub fn line(ui: &egui::Ui, stage: &tt::Stage, y: (f32, f32), line: &str, color: Color32) {
    if line.is_empty() {
        return;
    }
    let at = stage.mid(0.0, stage.pick(y.0, y.1));
    let style = tt::Type::body(stage, stage.pick(17.0, 14.0));
    let rect = tt::paragraph(
        ui.painter(),
        at,
        Align2::CENTER_TOP,
        stage.len(stage.pick(720.0, 560.0)),
        3,
        line,
        &style,
        color,
    );
    tt::named(ui, rect, line);
}

impl Controls {
    /// The moves and the raise. `ready`: it is the player's turn and
    /// everything is on screen; otherwise they stand there, not to be pressed.
    pub fn moves(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        view: &TableView,
        mine: &Mine,
        ready: bool,
        moves: bool,
    ) -> Option<Move> {
        let legal = mine.legal.filter(|_| ready).unwrap_or_default();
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
        for (i, (button, mv)) in [
            (&fold, Move::Fold),
            (&middle, mv),
            (&raise, Move::Raise { to: self.raise }),
        ]
        .into_iter()
        .enumerate()
        {
            let color = [kit::pal::coral(), kit::pal::mint(), kit::pal::amber()][i];
            let shown = button.face.clone();
            let mut action = Action::new(&button.name, &button.line, color).shows(&shown);
            // Not the player's turn: quiet, rather than dashed with no reason.
            let turn = ready && mine.legal.is_some();
            // The moves that count now are the only things that glow.
            action.heavy = turn;
            if !button.can && turn {
                action = action.cant(&button.line);
            }
            if !turn {
                action.line = "";
            }
            let rect = if stage.small {
                [stage.cx() - 334.0 + i as f32 * 226.0, 492.0, 216.0, 60.0]
            } else {
                [stage.cx() - 420.0 + i as f32 * 284.0, 746.0, 272.0, 72.0]
            };
            ui.add_enabled_ui(turn, |ui| {
                if press(ui, stage, rect, action, (24.0, 15.0), (19.0, 13.0), moves) {
                    chosen = Some(mv);
                }
            });
        }
        self.raising(ui, stage, view, &legal, moves);
        chosen
    }

    /// The slider, and Half pot, Pot and All in with what they come to.
    fn raising(
        &mut self,
        ui: &mut egui::Ui,
        stage: &tt::Stage,
        view: &TableView,
        legal: &banada_core::holdem::Legal,
        moves: bool,
    ) {
        let range = legal.raise;
        let (low, high) = range.unwrap_or((0, 0));
        let step = view.blinds.1.max(1);
        let call = legal.call.unwrap_or(0);
        let cx = stage.cx();
        let (label, track, presets) = if stage.small {
            let y = 564.0;
            (
                (cx - 334.0, y + 16.0),
                [cx - 226.0, y, 214.0, 32.0],
                [(cx + 2.0, 120.0), (cx + 128.0, 90.0), (cx + 224.0, 110.0)]
                    .map(|(x, w)| [x, y, w, 32.0]),
            )
        } else {
            (
                (cx - 420.0, 851.0),
                [cx - 302.0, 835.0, 254.0, 36.0],
                [(cx + 22.0, 138.0), (cx + 172.0, 108.0), (cx + 292.0, 128.0)]
                    .map(|(x, w)| [x, 834.0, w, 38.0]),
            )
        };
        let can = range.is_some() && low < high;
        let small = tt::Type::body(stage, stage.pick(14.0, 12.0));
        let at = stage.at(label.0, label.1);
        let said = tt::words(
            ui.painter(),
            at,
            Align2::LEFT_CENTER,
            stage.len(stage.pick(112.0, 100.0)),
            "Raise by more",
            &small,
            kit::pal::muted(),
        );
        tt::named(ui, said, "Raise by more");
        // The slider: a line with a ring on it.
        let rect = stage.area(track[0], track[1], track[2], track[3]);
        let sense = if can {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, ui.scope_id().with("raise-slider"), sense);
        response.widget_info(|| egui::WidgetInfo::slider(can, f64::from(self.raise), "Raise to"));
        let radius = stage.len(stage.pick(9.0, 8.0)).max(6.0);
        let (left, right) = (rect.left() + radius, rect.right() - radius);
        if can {
            if let Some(at) = response.interact_pointer_pos() {
                let part = ((at.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
                self.raise = low + (part * (high - low) as f32).round() as u32;
                ui.ctx().request_repaint();
            }
            if response.has_focus() {
                let keys = ui.input(|i| {
                    i64::from(i.key_pressed(egui::Key::ArrowRight))
                        - i64::from(i.key_pressed(egui::Key::ArrowLeft))
                });
                if keys != 0 {
                    self.raise =
                        u32::try_from((i64::from(self.raise) + keys * i64::from(step)).max(0))
                            .unwrap_or(high)
                            .clamp(low, high);
                }
            }
        }
        let part = if can {
            (self.raise - low) as f32 / (high - low) as f32
        } else {
            0.0
        };
        let painter = ui.painter();
        painter.line_segment(
            [
                pos2(rect.left(), rect.center().y),
                pos2(rect.right(), rect.center().y),
            ],
            Stroke::new(stage.len(2.0).max(1.0), kit::look().line),
        );
        let knob = pos2(egui::lerp(left..=right, part), rect.center().y);
        let color = if can {
            kit::pal::amber()
        } else {
            kit::pal::muted()
        };
        painter.circle_filled(knob, radius, kit::look().ground);
        painter.circle_stroke(knob, radius, Stroke::new(stage.len(2.0).max(1.5), color));
        if response.has_focus() {
            painter.circle_stroke(
                knob,
                radius + 3.0,
                Stroke::new(1.5, kit::look().accent_hover),
            );
        }
        // Their own scope: "All in" may be the raise's name too.
        let mut scope = ui.new_child(
            UiBuilder::new()
                .id_salt("holdem-presets")
                .max_rect(ui.max_rect()),
        );
        let shortcuts = [
            ("Half pot", range.map(|r| pot_raise(view, call, 50, r))),
            ("Pot", range.map(|r| pot_raise(view, call, 100, r))),
            ("All in", range.map(|r| r.1)),
        ];
        for (i, (name, to)) in shortcuts.into_iter().enumerate() {
            let face = to.map_or_else(|| name.to_owned(), |to| format!("{name} {}", thousands(to)));
            let color = if i == 2 {
                kit::pal::coral()
            } else {
                kit::pal::amber()
            };
            scope.add_enabled_ui(to.is_some(), |ui| {
                let action = Action::new(name, "", color).shows(&face);
                if press(
                    ui,
                    stage,
                    presets[i],
                    action,
                    (13.0, 13.0),
                    (12.0, 12.0),
                    moves,
                ) {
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
        let view = TableView {
            hand: 1,
            step: 0,
            street: banada_core::holdem::Street::Flop,
            button: 0,
            blinds: (10, 20),
            level: 0,
            board: vec![],
            pots: vec![100],
            bet: 40,
            turn: Some(0),
            seats: vec![],
            end: None,
        };
        assert_eq!(pot_raise(&view, 40, 100, (80, 1000)), 180);
        assert_eq!(pot_raise(&view, 40, 50, (80, 1000)), 110);
        assert_eq!(pot_raise(&view, 40, 100, (80, 120)), 120);
    }
}

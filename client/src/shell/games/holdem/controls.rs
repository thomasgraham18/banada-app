//! The moves under the table, for both tables: Fold, Check or Call, Raise, and
//! the raise slider. It only knows the `TableView` and the player's `Mine`.

use banada_core::holdem::{Mine, Move, TableView};

use super::super::*;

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

impl Controls {
    /// The row of moves. `ready`: it is the player's turn and everything is
    /// on screen. `extra` adds what stands after the raise's shortcuts.
    pub fn moves(&mut self, ui: &mut egui::Ui, view: &TableView, mine: &Mine, ready: bool, extra: impl FnOnce(&mut egui::Ui)) -> Option<Move> {
        let legal = mine.legal.filter(|_| ready).unwrap_or_default();
        if self.seen != (view.hand, view.step) {
            self.seen = (view.hand, view.step);
            self.raise = mine.legal.and_then(|l| l.raise).map_or(0, |r| r.0);
        }
        if let Some((low, high)) = legal.raise {
            self.raise = self.raise.clamp(low, high);
        }
        let mut chosen = None;
        let wide = kit::move_width(ui, 3).max(100.0);
        kit::centred_row(ui, "holdem-moves", |ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            if kit::move_button(ui, "Fold", ready && mine.legal.is_some(), false, wide) {
                chosen = Some(Move::Fold);
            }
            // The one in coral, in the middle.
            let (label, mv) = match legal.call {
                Some(call) => (format!("Call {call}"), Move::Call),
                None => ("Check".to_owned(), Move::Check),
            };
            if kit::move_button(ui, &label, legal.check || legal.call.is_some(), true, wide) {
                chosen = Some(mv);
            }
            let label = match legal.raise {
                Some((_, high)) if self.raise >= high => "All in".to_owned(),
                Some(_) => format!("Raise {}", self.raise),
                None => "Raise".to_owned(),
            };
            if kit::move_button(ui, &label, legal.raise.is_some(), false, wide) {
                chosen = Some(Move::Raise { to: self.raise });
            }
        });
        ui.add_space(space::XS);
        // As tall as the buttons from the start, so the slider sits level.
        let usual = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 30.0);
        kit::centred_row(ui, "holdem-raise", |ui| {
            // The row is that tall now; the slider keeps its own size.
            ui.spacing_mut().interact_size.y = usual;
            ui.spacing_mut().item_spacing.x = space::S;
            let range = legal.raise;
            let (low, high) = range.unwrap_or((0, 1));
            ui.spacing_mut().slider_width = 150.0;
            let slider = ui.add_enabled(range.is_some() && low < high, egui::Slider::new(&mut self.raise, low..=high.max(low)).show_value(false));
            slider.widget_info(|| egui::WidgetInfo::slider(range.is_some(), f64::from(self.raise), "Raise to"));
            let call = legal.call.unwrap_or(0);
            for (label, to) in [("Half pot", range.map(|r| pot_raise(view, call, 50, r))), ("Pot", range.map(|r| pot_raise(view, call, 100, r))), ("All in", range.map(|r| r.1))] {
                if kit::small_button(ui, label, to.is_some()) {
                    self.raise = to.unwrap_or(self.raise);
                    ui.ctx().request_repaint();
                }
            }
            extra(ui);
        });
        ui.spacing_mut().interact_size.y = usual;
        chosen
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

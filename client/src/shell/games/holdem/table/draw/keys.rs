//! The keys and chips, in fixed places that never move: dimmed until it is
//! your turn. Before and after a game, its choice and its button; beside the
//! table, "Hands", "Ask Mr. Walrus", your last hands and the tip.

use banada_core::holdem::{Legal, Move};
use banada_ui::tip::Tip;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Key, Rect, Sense};

use super::{
    super::{says, show::Stage},
    Input, Phase, Pressed, Table,
};
use crate::shell::games::{
    full_table::{ink, labels, places::Places, rack, Spot},
    tabletop as tt,
    thousands,
};

/// The lobby's keys answer to the number they say.
const COUNTS: [Key; 3] = [Key::Num3, Key::Num4, Key::Num5];

/// A move, a small key or a choice: `rack::poker_key` with a tip.
#[allow(clippy::too_many_arguments)]
fn key(ui: &mut egui::Ui, places: &Places, rect: Rect, letter: Option<(Key, &str)>, words: &str, color: Color32, (lit, picked, enabled): (bool, bool, bool), tip: &str) -> bool {
    let pressed = rack::poker_key(ui, places, &rack::PokerKey { rect, letter, words, color, lit, picked, enabled });
    if !tip.is_empty() {
        ui.interact(places.area(rect), Id::unique(("poker-tip", words)), Sense::hover()).tip(tip);
    }
    pressed
}

impl Table {
    pub(super) fn keys(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) -> Option<Pressed> {
        match &input.phase {
            Phase::Lobby { title, choices, chosen, go, .. } => {
                labels::title(ui, places, title);
                let mut pressed = None;
                for (k, words) in choices.iter().enumerate().take(3) {
                    let typed = choices.len() == 3 && rack::typed(ui, COUNTS[k]);
                    if key(ui, places, places.choice_key(k), None, words, rack::GREY, (false, k == *chosen, true), "") || typed {
                        pressed = Some(Pressed::Choice(k));
                    }
                }
                let go = rack::go(ui, places, go, "", false, !input.covered);
                go.then_some(Pressed::Go).or(pressed)
            }
            Phase::Over { go, .. } => rack::go(ui, places, go, "", false, !input.covered).then_some(Pressed::Go),
            Phase::Hand if input.leaving => self.leaving(ui, places, input),
            Phase::Hand => self.hand_keys(ui, places, input, legal),
        }
    }

    /// "Leave this game?"
    fn leaving(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) -> Option<Pressed> {
        let [stay, _, leave] = places.move_keys();
        // The table's keys are off; these two answer the question.
        rack::keys_off(ui.ctx(), false);
        let stayed = key(ui, places, stay, None, "Keep playing", ink::MINT, (false, false, true), "");
        let left = key(ui, places, leave, None, "Leave game", ink::CORAL, (false, false, true), "");
        rack::keys_off(ui.ctx(), true);
        let under = input.leave_costs;
        let style = labels::sans(places, places.pick(13.0, 12.0));
        let at = places.at(pos2(leave.center().x, leave.bottom() + places.pick(17.0, 13.0)));
        let r = tt::words(ui.painter(), at, Align2::CENTER_CENTER, places.len(leave.width() + 30.0), under, &style, ink::CORAL);
        tt::named(ui, r, under);
        stayed.then_some(Pressed::Stay).or(left.then_some(Pressed::Leave))
    }

    fn hand_keys(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) -> Option<Pressed> {
        let (view, mine) = (input.view?, input.mine);
        let out = mine.is_none_or(|m| self.show.folded(m.seat) || view.seats.get(m.seat).is_some_and(|s| s.out));
        if out || self.show.runout() {
            if let Some(note) = input.note {
                note_line(ui, places, note);
            }
            let skip = input.skip && mine.is_some() && self.show.stage() == Stage::Play && !self.show.runout() && !self.show.hurried();
            if skip && rack::quiet_box(ui, places, places.skip_key(), "Skip ahead", rack::letter::SKIP, "Skip ahead", false) {
                return Some(Pressed::Skip);
            }
            return None;
        }
        let me = mine?.seat;
        let spot = view.seats.get(me)?;
        let some = legal.filter(|l| l.raise.is_some());
        let to = some.and_then(|l| self.raise.to(&l));
        if !input.lesson {
            self.rack(ui, places, input, legal);
        }
        // Keys of this kind of game stand in the moves' row instead.
        if input.keys.iter().any(|k| !k.corner) {
            return None;
        }
        if input.show_cards {
            let violet = ink::VIOLET;
            return key(ui, places, places.show_key(), Some(rack::letter::SHOW), "Show my cards", violet, (false, false, true), "").then_some(Pressed::ShowCards);
        }
        let [fold, call, raise] = places.move_keys();
        let turn = legal.is_some();
        let mut pressed = None;
        let tip = legal.map_or_else(String::new, |l| says::fold_tip(&l, self.show.put_in(me)));
        if key(ui, places, fold, Some(rack::letter::FOLD), "Fold", ink::CORAL, (false, false, legal.is_some_and(|l| !l.check)), &tip) {
            pressed = Some(Pressed::Move(Move::Fold));
        }
        let face = says::call_face(legal.as_ref(), spot.stack);
        let tip = legal.map_or_else(String::new, |l| says::call_tip(&l));
        if key(ui, places, call, Some(rack::letter::CALL), &face, ink::MINT, (false, false, turn), &tip) {
            let check = legal.is_some_and(|l| l.check);
            pressed = Some(Pressed::Move(if check { Move::Check } else { Move::Call }));
        }
        let face = says::raise_face(some.as_ref(), to, view.bet);
        let tip = to.map_or_else(String::new, |to| says::raise_tip(to, spot.bet));
        let lit = some.is_some() && self.raise.any();
        if key(ui, places, raise, Some(rack::letter::RAISE), &face, ink::AMBER, (lit, false, some.is_some()), &tip) {
            pressed = to.map(|to| Pressed::Move(Move::Raise { to }));
        }
        pressed
    }

    /// The rack's chips and the small keys beside them.
    fn rack(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) {
        let some = legal.filter(|l| l.raise.is_some());
        let worth = self.raise.worth();
        let faces: Vec<(String, String)> = worth.iter().map(|&v| (thousands(v), format!("{} chip", thousands(v)))).collect();
        // What of your stack isn't in the raise yet: a chip over it can't be had.
        let left = input.mine.zip(input.view).and_then(|(m, v)| Some((m.seat, v.seats.get(m.seat)?.stack))).map_or(u32::MAX, |(me, own)| {
            own.saturating_sub(legal.map_or(0, |l| self.laid(input, &l, me)))
        });
        let chips: Vec<rack::RackChip> = faces.iter().zip(worth).map(|((label, name), v)| rack::RackChip { label, name, near: rack::near(left.into(), v) }).collect();
        let held = self.raise.held();
        let clicked = rack::rack(ui, places, &mut self.scene, &chips, held.unwrap_or(usize::MAX), some.is_some());
        match clicked {
            Some(rack::Racked::Pick(i) | rack::Racked::Side(i, _)) => {
                self.raise.take(i);
                ui.ctx().request_repaint();
            }
            // The chip in hand once more goes in the ring, as at Igloo 21.
            Some(rack::Racked::Again(i)) => {
                if let Some(legal) = some {
                    self.size(input, &legal, Some(Spot::Rack(i as u8)), |r, l| r.ring(l));
                }
                ui.ctx().request_repaint();
            }
            None => {}
        }
        let high = some.and_then(|l| l.raise).map_or(0, |r| r.1);
        let to = some.and_then(|l| self.raise.to(&l)).unwrap_or(0);
        let on = some.is_some();
        let enabled = [on && self.raise.can_undo(), on && self.raise.any(), on && to < high, on, on, on];
        let picked = self.raise.lit().map(|size| match size {
            super::super::Size::Half => rack::SmallKey::Half,
            super::super::Size::Pot => rack::SmallKey::Pot,
            super::super::Size::Max => rack::SmallKey::Max,
        });
        let pressed = rack::small_keys(ui, places, enabled, picked);
        let tips = [("", 0), ("", 1), (says::TIP_DOUBLE, 2), (says::TIP_HALF, 3), (says::TIP_POT, 4), (says::TIP_MAX, 5)];
        for (tip, i) in tips.into_iter().filter(|t| !t.0.is_empty()) {
            ui.interact(places.area(places.small_keys()[i]), Id::unique(("poker-small-tip", i)), Sense::hover()).tip(tip);
        }
        let (Some(key), Some(legal)) = (pressed, legal) else { return };
        // A quick pick's chips leave from your stack.
        let from: Option<Spot> = None;
        self.size(input, &legal, from, |raise, legal| {
            match key {
                rack::SmallKey::Undo => raise.undo(),
                rack::SmallKey::Clear => raise.clear(),
                rack::SmallKey::Double => raise.double(legal),
                rack::SmallKey::Half => raise.half(legal),
                rack::SmallKey::Pot => raise.pot(legal),
                rack::SmallKey::Max => raise.max(legal),
            }
            None
        });
        ui.ctx().request_repaint();
    }

    /// What stands beside the table.
    pub(super) fn corner(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) -> Option<Pressed> {
        let lobby = matches!(input.phase, Phase::Lobby { .. });
        let mut pressed = None;
        let asks = input.ask && legal.is_some();
        if asks {
            rack::ask_button(ui, places, true).then(|| pressed = Some(Pressed::Ask));
        } else if let Some(&last) = input.log.last().filter(|_| !lobby && !input.keys.iter().any(|k| k.corner)) {
            let keep = if places.poker.is_some_and(|p| p.tall) { 5 } else { 8 };
            let nets: Vec<i8> = input.log.iter().skip(input.log.len().saturating_sub(keep)).map(|n| n.signum() as i8).collect();
            let sign = if last > 0 { "+" } else if last < 0 { "-" } else { "" };
            let amount = thousands(u32::try_from(last.unsigned_abs()).unwrap_or(u32::MAX));
            labels::log(ui, places, &nets, &format!("{sign}{amount}"));
        }
        if let Some(amount) = input.tip.filter(|_| legal.is_none() && !input.leaving) {
            if rack::tip_button(ui, places, amount).clicked() {
                pressed = Some(Pressed::Tip);
            }
        }
        // "Hands" is a key of the drawing's even while something else is asked.
        // Watching on a tall table, its place is another player's: it goes down
        // to where your chips would lie.
        let watching = input.me.is_none() && places.poker.is_some_and(|p| p.tall);
        let at = places.hands_key().translate(vec2(0.0, if watching { 90.0 } else { 0.0 }));
        if rack::quiet_box(ui, places, at, "Hands", rack::letter::HANDS, "The hands, best to worst", self.list) {
            self.list = !self.list;
            ui.ctx().request_repaint();
        }
        // The keys of one kind of game: in the corner one under the other, or
        // side by side where the moves stand, as wide as they have room for.
        let row = places.skip_key();
        let [first, _, last] = places.move_keys();
        let count = input.keys.iter().filter(|k| !k.corner).count() as f32;
        let gap = places.pick(12.0, 8.0);
        let wide = row.width().min((last.right() - first.left() - (count - 1.0) * gap) / count.max(1.0));
        let mut x = places.cx - (count * wide + (count - 1.0).max(0.0) * gap) / 2.0;
        let mut down = 0.0;
        for (i, k) in input.keys.iter().enumerate() {
            let rect = if k.corner {
                down += 1.0;
                places.ask().translate(vec2(0.0, (down - 1.0) * (places.ask().height() + gap)))
            } else {
                x += wide + gap;
                Rect::from_min_size(pos2(x - wide - gap, row.top()), vec2(wide, row.height()))
            };
            if !input.leaving && rack::out_button(ui, places, rect, k.words, k.words, k.enabled) {
                pressed = Some(Pressed::Mode(i));
            }
        }
        pressed
    }
}

/// What to know while you have nothing to bet with.
fn note_line(ui: &egui::Ui, places: &Places, note: &str) {
    let [first, _, last] = places.move_keys();
    let style = labels::sans(places, places.pick(15.0, 12.0));
    let at = places.at(pos2(places.cx, places.rack - places.pick(30.0, 22.0)));
    let wide = places.len(last.right() - first.left());
    let r = tt::paragraph(ui.painter(), at, Align2::CENTER_TOP, wide, 4, note, &style, ink::MUTED);
    tt::named(ui, r, note);
}

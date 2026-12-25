//! Your own big moments at the friends' table, as solo has them: his card
//! turned slowly when much of yours rides, the press that ends that or a
//! count, and the rare hands. The count is `Show`'s. The round is settled on
//! the site by then: all this only holds back what your screen shows.

use banada_core::{
    blackjack::MAX_BET,
    rare::{found, Rare},
};

use super::*;
use crate::services::igloo_sound::{self, Hit};
use crate::shell::games::{
    cards::solo::{BIG, BIG_DRAWN, LATELY, LAY, LAY_DRAWN, LIFT, LIFT_AGAIN},
    full_table::{count, rack},
};
use cloth::{slow_secs, Turning};
use felt::his;

#[derive(Default)]
pub(super) struct Big {
    /// Rare hands counted into the book and not yet told: the top row waits.
    pub unsaid: Vec<Rare>,
    /// His turn is slow, and the room is not back yet.
    hushed: bool,
    /// Rounds whose end was watched, and the last of them turned slowly.
    turns: u64,
    last_slow: Option<u64>,
}

/// The rare hands of your own, once a round you came out ahead on is over.
pub(super) fn rare_of(answer: &Answer) -> Vec<Rare> {
    let mine = answer.mine().filter(|c| answer.over && !c.show && c.came().is_some_and(|g| 2 * g.shells + g.halves > 0));
    mine.map_or_else(Vec::new, |c| found(&[c.hands.as_slice()], &answer.walrus))
}

/// Is his turn a slow one? Asked of your stakes and your own cards alone.
fn slow(chair: &Chair) -> bool {
    let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
    let hands: u32 = chair.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
    let riding = if chair.fun { 0 } else { bet * hands + words::side_chips(&chair.sides).iter().sum::<u32>() + chair.insured };
    let mine: Vec<_> = chair.hands.iter().map(|h| (h.cards.as_slice(), h.outcome == Some(Outcome::Surrender))).collect();
    count::slow_flip(riding.into(), MAX_BET, &mine)
}

impl FriendsTable {
    /// Lay the next card, deciding first, as his turn begins, whether it is a
    /// slow one.
    pub(super) fn lay_cards(&mut self, ui: &egui::Ui, answer: &Answer, moves: bool, time: f64) {
        let left = self.service.left_ms();
        if answer.over && self.cloth.looked && !self.cloth.decided {
            self.cloth.reconcile(answer);
            if self.cloth.next(answer) == Some(None) {
                self.cloth.decided = true;
                self.big.turns += 1;
                let again = self.big.last_slow.is_some_and(|last| self.big.turns - last <= LATELY);
                let long = if again { LIFT_AGAIN } else { LIFT };
                // Not where the next round's clock has no time for it, and for
                // the result after it.
                let needs = (slow_secs(long, answer.walrus.len().saturating_sub(2)) * 1000.0) as u64 + BETS_NEED_MS;
                if moves && (left == 0 || left >= needs) && answer.mine().is_some_and(slow) {
                    self.big.last_slow = Some(self.big.turns);
                    self.anim.finish_count();
                    self.cloth.hush(long);
                    self.big.hushed = true;
                    igloo_sound::bed(0.1, 0.5);
                }
            }
        }
        // The clock ran down after all: nothing is held back any longer.
        if self.cloth.hushed() && (1..BETS_NEED_MS).contains(&left) {
            self.rush_cards(answer, time);
        }
        self.cloth.lay(ui, answer, moves, time);
    }

    /// After a slow turn the room comes back with the result, unless a count
    /// brings it on its last hit.
    pub(super) fn after_hush(&mut self, over: bool) {
        if over && std::mem::take(&mut self.big.hushed) && !self.anim.scene.counting() {
            igloo_sound::bed(1.0, 1.6);
        }
    }

    /// Move and sound what his card just did.
    pub(super) fn turn_his_card(&mut self, turning: Turning, round: u64, time: f64) {
        let card = |i| his(round, i);
        let scene = &mut self.anim.scene;
        match turning {
            Turning::Over(i) => {
                scene.quiet_turn(card(i));
                if scene.moves() {
                    igloo_sound::hit(Hit::Turn, time);
                }
            }
            Turning::Lift(i, long) => {
                scene.lift_card(card(i), long, if i == 1 { BIG } else { BIG_DRAWN });
                if i == 1 {
                    igloo_sound::hit(Hit::Lift, time + 0.45 * long);
                }
            }
            Turning::Lay(i) => {
                let (long, big, snap) = if i == 1 { (LAY, BIG, Hit::Snap) } else { (LAY_DRAWN, BIG_DRAWN, Hit::QuickSnap) };
                scene.lay_card(card(i), long, big);
                igloo_sound::hit(snap, time + 0.62 * long);
            }
        }
    }

    fn rush_cards(&mut self, answer: &Answer, time: f64) {
        if let Some(i) = self.cloth.rush(answer, time) {
            igloo_sound::cancel();
            igloo_sound::hit(Hit::Snap, time);
            self.anim.scene.quiet_turn(his(self.cloth.round, i));
        }
    }

    /// The presses on a result: the first only ends a count or the hush, the
    /// next hurries the result away.
    pub(super) fn presses(&mut self, ui: &mut egui::Ui, places: &Places, table: Rect, answer: &Answer, ended: bool, time: f64) {
        let hushed = self.cloth.hushed();
        let any_key = self.anim.counting_sides() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. })));
        let rushing = hushed || self.anim.scene.counting();
        if !rushing && !ended {
            return;
        }
        // (A tip is not a press on the table.)
        let on_tip = !rushing && ui.input(|i| i.pointer.interact_pos()).is_some_and(|at| places.area(places.tip()).contains(at));
        let again = rack::repeat_typed(ui);
        self.bet.again |= again;
        let pressed = hurried(ui, table) || again || any_key;
        if rushing {
            if pressed && self.anim.scene.counting() {
                self.anim.scene.skip_count();
            } else if pressed {
                self.rush_cards(answer, time);
            }
        } else if pressed && !on_tip && self.stood.is_some_and(|s| time - s.1 >= SKIP_AFTER) {
            self.cleared = Some(answer.round);
        }
        if pressed {
            ui.ctx().request_repaint();
        }
    }

    /// The page was left: nothing more is heard of a count or a hush.
    pub(super) fn hush_all(&mut self) {
        if std::mem::take(&mut self.big.hushed) || self.anim.scene.counting() {
            igloo_sound::cancel();
            igloo_sound::bed(1.0, 1.6);
        }
        self.anim.scene.drop_count();
        igloo_sound::stakes(0);
        self.big.unsaid.clear();
    }
}

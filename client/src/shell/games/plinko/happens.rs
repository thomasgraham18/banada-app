//! What the board sets off: sounds, lights and the buddies, the arch filling
//! and sinking, and the fire.

use banada_ui::burner;
use eframe::egui;

use super::{
    board::{self, Event, INKS},
    brush::Brush,
    layout::Layout,
    lights::Look,
    logic, Plinko, RESTS, SINKS, WRITE,
};
use crate::{
    games::plinko::{self as rules, FULL},
    services::plinko_sounds::{self as sounds, Cue},
    shell::games::Desk,
};

impl Plinko {
    /// What the board has just done: its sounds, lights and buddies.
    pub(super) fn hear(&mut self, lay: &Layout, events: &[Event]) {
        let now = self.board.time;
        let side = |x: f32| (x - lay.cx) / 480.0;
        for &event in events {
            match event {
                Event::Block { row, steps, x } => sounds::play(Cue::Block { row: row as u8, steps: steps as i8, side: side(x) }),
                Event::Close => sounds::play(Cue::Close),
                Event::Landed { k, x } => {
                    let tenths = rules::PAYS[k];
                    sounds::play(Cue::Land { tenths, side: side(x) });
                    if tenths >= 100 {
                        let big = tenths >= 1000;
                        self.lights.spot(lay.slot_x(k), lay.slots, if big { Look::Sky } else { Look::Gold }, now, big);
                        self.crew.all_happy(now);
                        self.crew.walrus("nod", now);
                    }
                    if tenths >= 1000 {
                        self.says = Some((logic::NEVER, now + 2.6));
                        self.shake = Some(now);
                    }
                }
            }
        }
    }

    /// The arch eases to where it is, and sinks when nothing is dropped.
    pub(super) fn arch(&mut self, desk: &mut Desk, dt: f32) {
        let wet = !self.board.waiting.is_empty();
        if self.board.balls.is_empty() && !wet && self.board.time - self.board.last_drop > RESTS && self.board.fill > 0.0 {
            self.board.fill = (self.board.fill - dt * FULL as f32 / SINKS).max(0.0);
            let fill = self.board.fill as u32;
            if fill < desk.igloo.get().plinko.fill {
                desk.igloo.update_often(WRITE, |s| s.plinko.sink(fill));
            }
        }
        let to = (self.board.fill / FULL as f32).max(self.board.waiting.len() as f32 / rules::POUR as f32) * rules::BLOCKS as f32;
        self.level += (to.min(rules::BLOCKS as f32) - self.level) * (1.0 - (-dt * 7.0).exp());
        let full = (self.level + 0.02) as u32;
        if full > self.lit && !wet {
            sounds::play(Cue::Arch(full));
        }
        self.lit = full;
    }

    pub(super) fn fire(&self, ui: &egui::Ui, brush: &Brush) {
        let lay = brush.lay;
        let px = lay.u * ui.ctx().pixels_per_point();
        let time = (self.board.time % 600.0) as f32;
        let rgb = |ink: u32, heat: f32| {
            let part = |at: u32| f32::from((ink >> at) as u8) / 255.0;
            [part(16), part(8), part(0), heat]
        };
        if self.board.keys.iter().any(|k| k.heat > 0.08) {
            let slot = std::array::from_fn(|k| rgb(board::slot_ink(k), self.board.keys[k].heat));
            brush.add(burner::slots(lay.rect(lay.fire()), burner::Slots { time, px, slot, at: [[0.0; 2]; 13] }));
        }
        if self.rack.heat.iter().any(|h| *h > 0.08) {
            let area = lay.chip_fire();
            let at = lay.chips();
            let slot = std::array::from_fn(|i| rgb(INKS[i], self.rack.heat[i]));
            let at = std::array::from_fn(|i| [at[i].x - area.left(), area.bottom() - (at[i].y + self.rack.lift[i].0)]);
            brush.add(burner::chips(lay.rect(area), burner::Chips { time, px, slot, at }));
        }
    }
}

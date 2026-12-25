//! The ice's time: fixed steps of a sixtieth, and whether anything still moves.

use super::{world::STEP, Ice};
use crate::services::brick_sounds::{self, Cue};

impl Ice {
    /// Lets `passed` seconds go by, in steps of a sixtieth.
    pub(super) fn pass(&mut self, passed: f64) {
        if self.freeze > 0.0 {
            self.freeze -= passed as f32;
            if self.freeze <= 0.0 {
                self.blow_up();
            }
            return;
        }
        self.owed += passed;
        let mut steps = 0;
        while self.owed >= f64::from(STEP) - 1e-6 && steps < 3 {
            self.owed -= f64::from(STEP);
            self.step();
            steps += 1;
        }
        self.owed = self.owed.min(f64::from(STEP));
    }

    fn step(&mut self) {
        self.clock += f64::from(STEP);
        while self.rain.first().is_some_and(|&at| at <= self.clock) {
            self.rain.remove(0);
            self.rain();
        }
        self.carry();
        self.nudge_toys();
        let bumps = self.world.step();
        self.settle_toys(bumps);
        if self.pass_cube() {
            if self.moves {
                self.fx.shake = self.fx.shake.max(0.55);
            }
            self.jolt(5.0);
            brick_sounds::play(Cue::Slam);
        }
        self.pass_buds();
        self.pass_arch();
        self.fx.pass(STEP, self.cam.k);
        let target = if self.box_wanted() { 1.0 } else { 0.0 };
        self.show_box += (target - self.show_box) * (STEP * 9.0).min(1.0);
        if (target - self.show_box).abs() < 0.02 {
            self.show_box = target;
        }
    }

    fn box_wanted(&self) -> bool {
        self.clock < self.box_for || self.held.is_some() || self.over_brick.is_some()
    }

    /// Whether anything is still on its way somewhere.
    pub(super) fn moving(&self) -> bool {
        let loose = self.toys.iter().any(|t| {
            t.go.is_some() || t.gone.is_some() || t.flash > 0.0 || !self.body(t).is_sleeping()
        });
        loose
            || self.press.is_some()
            || self.held.is_some()
            || self.freeze > 0.0
            || !self.rain.is_empty()
            || self.cube.moving()
            || self.fx.moving()
            || self.buds_moving()
            || self.arch_moving()
            || self.clock < self.box_for
            || self.show_box != if self.box_wanted() { 1.0 } else { 0.0 }
    }
}

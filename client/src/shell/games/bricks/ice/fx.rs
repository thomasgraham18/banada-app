//! What flies and fades: sparks, popped numbers, rings on the ice; and the
//! dice they are thrown with.

use eframe::egui::{Color32, Pos2};

/// Small, quick and seeded: nothing here needs to be fair.
pub(super) struct Dice(u64);

impl Default for Dice {
    fn default() -> Self {
        Dice(0x9e37_79b9_7f4a_7c15)
    }
}

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + self.roll() * (b - a)
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n.saturating_sub(1))
    }

    pub fn side(&mut self) -> f32 {
        if self.roll() < 0.5 { -1.0 } else { 1.0 }
    }

    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

pub(super) struct Spark {
    pub at: Pos2,
    pub vel: eframe::egui::Vec2,
    pub t: f32,
    pub life: f32,
    pub color: Color32,
    pub r: f32,
}

pub(super) struct Pop {
    pub words: String,
    pub at: Pos2,
    /// How far it drifts sideways.
    pub drift: f32,
    pub color: Color32,
    pub t: f32,
    pub life: f32,
    pub big: f32,
}

/// A ring spreading where the ice was tapped.
pub(super) struct Ripple {
    pub x: f32,
    pub z: f32,
    pub t: f32,
}

#[derive(Default)]
pub(super) struct Fx {
    pub sparks: Vec<Spark>,
    pub pops: Vec<Pop>,
    pub ripples: Vec<Ripple>,
    pub shake: f32,
}

impl Fx {
    pub fn spray(&mut self, dice: &mut Dice, at: Pos2, color: Color32, n: usize, k: f32) {
        for _ in 0..n {
            if self.sparks.len() >= 90 {
                break;
            }
            let (turn, fast) = (dice.between(0.0, std::f32::consts::TAU), dice.between(60.0, 260.0) * k);
            let vel = eframe::egui::vec2(turn.cos() * fast, turn.sin() * fast - 90.0 * k);
            self.sparks.push(Spark { at, vel, t: 0.0, life: dice.between(0.25, 0.5), color, r: dice.between(1.2, 2.8) * k });
        }
    }

    pub fn pop(&mut self, dice: &mut Dice, words: String, at: Pos2, color: Color32, life: f32, big: f32) {
        // Many numbers at once: the oldest hurry off.
        if words.starts_with('+') && self.pops.iter().filter(|p| p.words.starts_with('+')).count() > 5 {
            let old = self.pops.iter_mut().filter(|p| p.words.starts_with('+'));
            for (p, gone) in old.zip([0.75, 0.6]) {
                p.t = p.t.max(p.life * gone);
            }
        }
        self.pops.push(Pop { words, at, drift: dice.between(-46.0, 46.0), color, t: 0.0, life, big });
    }

    pub fn ripple(&mut self, x: f32, z: f32) {
        self.ripples.push(Ripple { x, z, t: 0.0 });
        if self.ripples.len() > 6 {
            self.ripples.remove(0);
        }
    }

    pub fn pass(&mut self, dt: f32, k: f32) {
        for s in &mut self.sparks {
            s.t += dt;
            s.vel.y += 620.0 * k * dt;
            s.at += s.vel * dt;
        }
        self.sparks.retain(|s| s.t < s.life);
        for p in &mut self.pops {
            p.t += dt;
        }
        self.pops.retain(|p| p.t < p.life);
        for r in &mut self.ripples {
            r.t += dt;
        }
        self.ripples.retain(|r| r.t < 0.5);
        self.shake *= (-dt * 7.0).exp();
        if self.shake < 0.02 {
            self.shake = 0.0;
        }
    }

    pub fn moving(&self) -> bool {
        !self.sparks.is_empty() || !self.pops.is_empty() || !self.ripples.is_empty() || self.shake > 0.0
    }
}

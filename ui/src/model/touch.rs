//! What the mouse does to one of them: its head leans into a hand that strokes
//! it, a poke makes all of it wobble, and lifted off the ground it hangs from
//! the hand with its legs dangling.

use super::cloth::{back, between, plus, sub, way};
use super::{at, dot, turn_by, turn_of, turned, unit, Held, Mat, Model, Place, V3};

/// What it feels this moment, in units of its model as seen: right and up.
#[derive(Clone, Copy, Default)]
pub(crate) struct Touch {
    /// Where the mouse is from its feet, and how far it went since the last time.
    pub hand: Option<[f32; 2]>,
    pub stroked: [f32; 2],
    /// It was pressed just now.
    pub poked: bool,
    /// It hangs from the hand.
    pub lifted: bool,
    /// How far it was moved itself, such as by walking across the screen.
    pub moved: [f32; 2],
    /// How far it is turned, to know what is right and up.
    pub yaw: f32,
}

impl Touch {
    /// A way as seen, in the model's own space.
    pub(super) fn own(&self, [x, y]: [f32; 2]) -> V3 {
        let (sin, cos) = self.yaw.sin_cos();
        [x * cos, y, x * sin]
    }
}

/// A weight on a spring: how often it swings in a second, and how soon that stops.
#[derive(Clone, Copy, Default)]
struct Spring {
    now: f32,
    speed: f32,
}

impl Spring {
    fn on(&mut self, to: f32, often: f32, stop: f32, passed: f32) {
        let steps = (passed * 240.0).ceil().max(1.0);
        let (dt, w) = (passed / steps, often * std::f32::consts::TAU);
        for _ in 0..steps as u32 {
            self.speed += ((to - self.now) * w * w - 2.0 * stop * w * self.speed) * dt;
            self.now += self.speed * dt;
        }
    }
}

/// Seconds of stroking after which it is all given over to it.
const SOON: f32 = 0.35;
/// How far it leans into a stroking hand (radians), how far its tail goes
/// each way, and how often in a second.
const PRESS: f32 = 0.28;
const WAG: f32 = 0.5;
const WAGS: f32 = 2.5;

/// The most it leans over from a poke, or hangs askew.
const ASKEW: f32 = 0.45;
/// How far one on all fours tips its nose up in the hand (radians).
const DROOP: f32 = 0.5;
/// The new way of hanging in the hand, not yet approved by Thomas: `false` is
/// the old one.
const NEW_DANGLE: bool = true;

#[derive(Default)]
pub(super) struct Felt {
    /// How much it has been stroked of late, and what that does (0 to 1).
    rubbed: f32,
    pub stroke: f32,
    /// Seconds its tail has been wagging, as a stroke goes on.
    wagged: f32,
    /// Where on its head the hand is, -1 to 1.
    side: [f32; 2],
    /// How far all of it leans over, to the right as seen.
    lean: Spring,
    /// How much it hangs (0 to 1).
    hangs: f32,
    /// How long it has been kicking about up there.
    kicked: f32,
    /// Its limbs, each a little slower than the one before.
    limbs: Vec<(Limb, [Spring; 2])>,
}

struct Limb {
    node: usize,
    /// Its middle, from the joint, standing still.
    tip: V3,
}

/// The middle of its head as seen from its feet, and how large that is.
fn head(model: &Model, places: &[Mat], yaw: f32) -> Option<([f32; 2], f32)> {
    let find = |name: &str| model.nodes.iter().position(|n| n.name == name);
    let seen = |i: usize| at(&super::mul(&turned([super::TILT, 0.0, 0.0]), &turned([0.0, yaw, 0.0])), at(&places[i], [0.0; 3]));
    let (top, eyes) = (seen(find("at_head")?), seen(find("at_eyes")?));
    let middle = [(top[0] + eyes[0]) / 2.0, (top[1] + eyes[1]) / 2.0];
    Some((middle, (1.3 * (top[1] - eyes[1]).abs()).max(4.5 * model.size)))
}

impl Felt {
    /// What `touch` does to it. Gives how hard it was pressed together by it.
    pub(super) fn feel(&mut self, model: &Model, held: &mut Held, touch: &Touch, passed: Option<f32>) -> f32 {
        let Some(passed) = passed.filter(|p| *p > 1e-4) else { return 0.0 };
        let near = |slow: f32| 1.0 - (-passed / slow).exp();
        let mut pushed = 0.0;
        let places = model.placed(held);
        if let Some((middle, round)) = head(model, &places, touch.yaw) {
            // Stroked: the hand moves about on its head.
            let off = touch.hand.map(|h| [(h[0] - middle[0]) / round, (h[1] - middle[1]) / round]).filter(|o| o[0].hypot(o[1]) < 1.15);
            let went = touch.stroked[0].hypot(touch.stroked[1]) / round;
            self.rubbed *= (-passed / 0.7f32).exp();
            if off.is_some() && !touch.lifted {
                // A mouse that only passes by is no stroke.
                self.rubbed += went.min(passed * 4.0) * 0.45;
            }
            self.stroke += ((self.rubbed * 1.6 - 0.25).clamp(0.0, 1.0) - self.stroke) * near(SOON);
            self.wagged = if self.stroke > 0.05 { self.wagged + passed } else { 0.0 };
            if let Some(off) = off {
                (0..2).for_each(|i| self.side[i] += (off[i].clamp(-1.0, 1.0) - self.side[i]) * near(0.12));
            }
            // Poked: it gives, away from the finger, and wobbles back.
            if let Some([x, y]) = touch.hand.filter(|_| touch.poked) {
                let high = middle[1] + round;
                if y > 0.0 && y < high && (x - middle[0] * y / high).abs() < round * 1.2 {
                    let side = ((x - middle[0]) / round).clamp(-1.0, 1.0);
                    // High up it goes over further.
                    self.lean.speed -= side.signum() * (0.35 + 0.65 * side.abs()) * (0.5 + y / high) * 2.2;
                    pushed = 1.0;
                }
            }
        }
        let to = if touch.lifted { 1.0 } else { 0.0 };
        self.hangs += (to - self.hangs) * near(if touch.lifted { 0.09 } else { 0.05 });
        let hangs = self.hangs;
        // Hanging, its body stays behind the hand.
        self.lean.speed += touch.moved[0] / model.size * 0.16 * hangs;
        let (often, stop) = if touch.lifted { (1.3, 0.22) } else { (2.6, 0.2) };
        self.lean.on(0.0, often, stop, passed);
        self.lean.now = self.lean.now.clamp(-1.2, 1.2);
        self.limp(model, held, touch, passed);
        self.bow(model, held, touch);
        pushed
    }

    /// Its head into the hand, and all of it askew.
    fn bow(&self, model: &Model, held: &mut Held, touch: &Touch) {
        let find = |name: &str| model.nodes.iter().position(|n| n.name == name);
        if let Some(i) = find("head").filter(|_| self.stroke > 1e-3) {
            let place = &mut held.0[i];
            let [x, y] = self.side;
            // Towards the hand and up against it.
            place.turn = turn_by(turn_of([-0.16 * self.stroke * (0.3 + 0.7 * y), 0.14 * self.stroke * x, -0.36 * self.stroke * x]), place.turn);
            place.at[1] += 0.25 * model.size * self.stroke;
        }
        // And wags, if it has a tail.
        if let Some(i) = find("tail").filter(|_| self.stroke > 1e-3) {
            let by = self.stroke * (self.wagged * WAGS * std::f32::consts::TAU).sin();
            held.0[i].turn = turn_by(turn_of([0.0, WAG * by, 0.6 * WAG * by]), held.0[i].turn);
        }
        let (Some(root), Some(neck)) = (find("root"), find("at_neck")) else { return };
        // All of it goes over towards the hand that strokes it.
        let lean = ASKEW * (self.lean.now / ASKEW).tanh() + PRESS * self.stroke * self.side[0];
        // Held by the scruff, one on all fours hangs from it: nose up, its hind end below.
        let droop = if NEW_DANGLE && model.on_all_fours(held) { DROOP * self.hangs } else { 0.0 };
        if lean.abs() < 1e-5 && droop < 1e-4 {
            return;
        }
        let neck = at(&model.placed(held)[neck], [0.0; 3]);
        let place = &mut held.0[root];
        // About its feet, or about where the hand has it.
        let about = plus(place.at, sub(neck, place.at), self.hangs);
        // The way towards us, about which it turns: right is the clock's way.
        let (x, z) = (-touch.yaw.sin(), touch.yaw.cos());
        let (sin, cos) = (-lean / 2.0).sin_cos();
        let turn = [x * sin, 0.0, z * sin, cos];
        let around = Place { at: [0.0; 3], turn, stretch: [1.0; 3] }.matrix();
        place.at = plus(about, at(&around, sub(place.at, about)), 1.0);
        place.turn = turn_by(turn, place.turn);
        let turn = turn_of([-droop, 0.0, 0.0]);
        let around = Place { at: [0.0; 3], turn, stretch: [1.0; 3] }.matrix();
        place.at = plus(neck, at(&around, sub(place.at, neck)), 1.0);
        place.turn = turn_by(turn, place.turn);
    }

    /// Its legs and arms hang down and dangle.
    fn limp(&mut self, model: &Model, held: &mut Held, touch: &Touch, passed: f32) {
        let hangs = self.hangs;
        if hangs < 1e-3 {
            self.limbs.clear();
            self.kicked = 0.0;
            return;
        }
        self.kicked += passed;
        let four = NEW_DANGLE && model.on_all_fours(held);
        if self.limbs.is_empty() {
            self.limbs = model.limbs().into_iter().map(|l| (l, <[Spring; 2]>::default())).collect();
        }
        let places = model.placed(held);
        for (n, (limb, springs)) in self.limbs.iter_mut().enumerate() {
            let place = &mut held.0[limb.node];
            let tip = way(&places[limb.node], limb.tip);
            let long = dot(tip, tip).sqrt().max(1e-3);
            // Its end stays behind when the rest is moved.
            for (k, spring) in springs.iter_mut().enumerate() {
                spring.now -= touch.moved[k];
                spring.on(0.0, 1.7 - 0.13 * (n % 4) as f32, 0.16, passed);
                let most = long * 0.9;
                spring.now = most * (spring.now / most).tanh();
            }
            // Arms less, or it looks stiff.
            let name = &model.nodes[limb.node].name;
            let fore = name.starts_with("arm_") || NEW_DANGLE && name.starts_with("foreleg_");
            let down = if fore && !four { 0.45 } else if four { 0.95 } else { 0.8 } * hangs;
            let mut to = plus(tip.map(|v| v / long * (1.0 - down)), [0.0, -1.0, 0.0], down);
            // Straight down is how it stands, so it also lets them go: apart, a
            // little forward, and kicking by turns.
            let side = at(&places[limb.node], [0.0; 3])[0].signum();
            let kick = (self.kicked * 5.5 + n as f32 * 2.1).sin();
            let (out, ahead) = match (four, fore) {
                (true, true) => (0.14, 0.12 + 0.2 * kick),
                (true, false) => (0.22, -0.2 + 0.25 * kick),
                (false, true) => (0.55 + 0.12 * kick, 0.1),
                (false, false) => (0.16, 0.2 + 0.35 * kick),
            };
            to = unit(plus(unit(to), [side * out, 0.0, ahead], if NEW_DANGLE { hangs } else { 0.0 }));
            let behind = touch.own([springs[0].now / long, 0.0]);
            // Dropped or pulled up, they fly up or stretch.
            let up = (springs[1].now / long).max(0.0) * 0.6;
            to = unit(plus(plus(to, behind, hangs), tip.map(|v| v / long), up * hangs));
            let parent = model.nodes[limb.node].parent.map_or(super::ONE, |p| places[p]);
            let turn = between(back(&parent, tip), back(&parent, to));
            place.turn = turn_by(turn, place.turn);
        }
    }
}

impl Model {
    /// Do its forelegs stand well ahead of its hind legs?
    fn on_all_fours(&self, held: &Held) -> bool {
        let places = self.placed(held);
        let ahead = |names: &[&str]| self.nodes.iter().position(|n| names.contains(&n.name.as_str())).map(|i| at(&places[i], [0.0; 3])[2]);
        ahead(&["arm_l", "foreleg_l"]).zip(ahead(&["leg_l", "hindleg_l"])).is_some_and(|(fore, hind)| fore - hind > 5.0 * self.size)
    }

    /// The legs and arms it has, each by its first joint.
    fn limbs(&self) -> Vec<Limb> {
        let names = ["leg_", "arm_", "foreleg_", "hindleg_", "foot_", "flipper_", "paw_"];
        let is = |i: usize| names.iter().any(|n| self.nodes[i].name.starts_with(n));
        let mut out = Vec::new();
        for i in (0..self.nodes.len()).filter(|i| is(*i)) {
            if self.nodes[i].parent.is_some_and(is) {
                continue;
            }
            let hung = self.hung(i);
            if hung.is_empty() {
                continue;
            }
            // Where the next joint is, it goes that way; else to its middle.
            let next = self.nodes.iter().find(|n| n.parent == Some(i) && names.iter().any(|m| n.name.starts_with(m)));
            let middle = || std::array::from_fn(|k| hung.iter().map(|p| p[k]).sum::<f32>() / hung.len() as f32);
            let tip: V3 = next.map_or_else(middle, |n| n.rest.at);
            if dot(tip, tip) > 0.01 {
                out.push(Limb { node: i, tip });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    /// Thomas's: it leans into a stroke, and it shows: all of it, and its tail.
    #[test]
    fn a_stroke_moves_all_of_it() {
        use banada_core::buddy::{Species, Stage};
        let fox = crate::model_files::of(Species::Fox, false, Stage::Grown).unwrap();
        let model = &fox.model;
        let still = fox.model.hold(&Stance::default());
        let [x, y] = model.gaze_from(&still, 0.0).unwrap();
        let (mut felt, mut held) = (Felt::default(), still.clone());
        for n in 0..88 {
            held = still.clone();
            let by = if n % 4 < 2 { 2.0 } else { -2.0 };
            felt.feel(model, &mut held, &Touch { hand: Some([x + 3.0, y]), stroked: [by, 0.0], ..Touch::default() }, Some(1.0 / 30.0));
        }
        let turned = |name: &str| {
            let i = model.nodes.iter().position(|n| n.name == name).unwrap();
            held.0[i].turn.iter().zip(still.0[i].turn).map(|(a, b)| (a - b).abs()).sum::<f32>()
        };
        assert!(felt.stroke > 0.8, "{}", felt.stroke);
        assert!(turned("root") > 0.05 && turned("tail") > 0.05, "{} {}", turned("root"), turned("tail"));
    }

    use super::*;
    use crate::model::Stance;
    use crate::model_files::glb;

    #[test]
    fn one_on_all_fours_dangles_while_it_is_held_still() {
        if !NEW_DANGLE {
            return;
        }
        let fox = Model::read(&glb("fox", 2).unwrap()).unwrap();
        let find = |name: &str| fox.nodes.iter().position(|n| n.name == name).unwrap();
        // How much higher its shoulder is than its hip, and how far its forepaw moves in a moment.
        let after = |lifted: bool, ticks: usize| {
            let (mut felt, mut held) = (Felt::default(), fox.hold(&Stance::default()));
            for _ in 0..ticks {
                held = fox.hold(&Stance::default());
                felt.feel(&fox, &mut held, &Touch { lifted, ..Touch::default() }, Some(1.0 / 30.0));
            }
            let places = fox.placed(&held);
            let high = |name| at(&places[find(name)], [0.0; 3])[1];
            (high("arm_l") - high("leg_l"), at(&places[find("arm_l_3")], [0.0; 3])[2])
        };
        let (standing, _) = after(false, 60);
        let (hanging, paw) = after(true, 60);
        assert!(hanging - standing > 2.0 * fox.size, "its hind end doesn't drop: {standing} {hanging}");
        assert!((after(true, 66).1 - paw).abs() > 0.2 * fox.size, "it hangs stiff");
    }
}

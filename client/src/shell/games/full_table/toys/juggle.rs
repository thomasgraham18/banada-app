//! Your bet while a hand is being played: press it and the chips toss, hit
//! them in the air to keep them up. The bet itself never moves.

use std::collections::HashMap;

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Pos2, Rect, Sense};

use banada_ui as kit;

use super::physics::{Toss, LIFT, REACH};
use crate::services::chip_sounds::{handled, Handling};
use crate::shell::games::full_table::{chips, draw, Pile, Places, Xf};
use banada_ui::chip_sets::ChipSet;

/// A bet that lay on the table this frame: where its place is (units), how
/// wide its chips are (units), the chips from the bottom up and what is
/// written on them.
struct Lies {
    pile: Pile,
    at: Pos2,
    d: f32,
    chips: Vec<usize>,
    words: String,
}

#[derive(Default)]
pub struct Juggles {
    lies: Vec<Lies>,
    tosses: HashMap<Pile, Toss>,
}

/// The middle of the lowest chip's face of a pile of `n` at `at`.
fn foot(at: Pos2, d: f32, n: usize) -> Pos2 {
    at + vec2(0.0, chips::sits(n) * d / 100.0)
}

impl Juggles {
    /// The pile `pile` lies at `at` this frame. True when its chips are up: the
    /// table then leaves it to `finish`, which draws them one by one.
    pub fn lies(&mut self, pile: Pile, at: Pos2, d: f32, chips: &[usize], words: &str) -> bool {
        self.lies.push(Lies {
            pile,
            at,
            d,
            chips: chips.to_vec(),
            words: words.to_owned(),
        });
        self.tosses.get(&pile).is_some_and(|t| {
            t.bodies.len() == chips.len()
                && t.bodies
                    .iter()
                    .any(|b| b.up || b.h > 0.0 || b.x != 0.0 || b.tilt != 0.0 || b.squash > 0.0)
        })
    }

    /// Where the tossed chips of `pile`, which lies at `at` and is `d` across
    /// (points), are: the middle of each face.
    pub fn faces(&self, pile: Pile, at: Pos2, d: f32) -> Vec<Pos2> {
        let Some(toss) = self.tosses.get(&pile) else { return Vec::new() };
        let base = foot(at, d, toss.bodies.len());
        toss.bodies.iter().map(|b| base + vec2(b.x * d, -(b.h + b.rest * LIFT) * d)).collect()
    }

    /// Is any tossed bet still in the air?
    pub fn up(&self) -> bool {
        self.tosses.values().any(Toss::aloft)
    }

    /// Presses, flight and drawing, at the end of the frame.
    pub fn finish(
        &mut self,
        ui: &egui::Ui,
        places: &Places,
        set: Option<ChipSet>,
        now: f64,
        moves: bool,
    ) {
        let lies = std::mem::take(&mut self.lies);
        if !moves {
            self.tosses.clear();
            return;
        }
        self.tosses.retain(|pile, t| {
            lies.iter()
                .any(|l| l.pile == *pile && l.chips.len() == t.bodies.len())
        });
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let dt = ui.input(|i| i.stable_dt).min(0.032);
        for (n, l) in lies.iter().enumerate() {
            let d = places.len(l.d);
            let base = foot(places.at(l.at), d, l.chips.len());
            if let Some(p) = pointer {
                // In chip widths from the lowest face, upwards.
                let (x, y) = ((p.x - base.x) / d, (base.y - p.y) / d);
                let on_pile = x.abs() <= 0.5 && y >= -0.4 && y <= 0.4 + LIFT * l.chips.len() as f32;
                let near = self
                    .tosses
                    .get(&l.pile)
                    .map(|t| t.near(x, y))
                    .unwrap_or_default();
                if on_pile || !near.is_empty() {
                    let at = Rect::from_center_size(p, vec2(REACH, REACH) * 4.0);
                    let response = ui
                        .interact(at, ui.scope_id().with(("juggle", n)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if pressed && response.hovered() | response.is_pointer_button_down_on() {
                        let toss = self
                            .tosses
                            .entry(l.pile)
                            .or_insert_with(|| Toss::new(l.chips.len()));
                        if on_pile {
                            toss.press(x * 2.0);
                        } else {
                            // As far as the felt goes to the left.
                            let felt = places.at(pos2(places.cx - places.rx + 10.0, 0.0)).x;
                            let wall = (((felt - base.x) / d).max(-3.4), 3.4);
                            let chance =
                                ((now * 977.0).fract() as f32, (now * 613.0).fract() as f32);
                            toss.juggle(&near, wall, chance);
                        }
                        let force = if on_pile { 0.4 } else { 0.7 };
                        handled(if on_pile { Handling::Toss } else { Handling::Hit }, 1, force);
                    }
                }
            }
            let Some(toss) = self.tosses.get_mut(&l.pile) else {
                continue;
            };
            let frame = toss.step(dt);
            if let Some(hard) = frame.clack {
                handled(Handling::Land, 1, hard);
            }
            if !frame.busy && !toss.aloft() {
                continue;
            }
            ui.ctx().request_repaint();
            paint(ui.painter(), toss, set, places.small, l, base, d);
            if toss.streak >= 3 {
                let at = base + vec2(-0.8 * d, -0.2 * d);
                ui.painter().text(
                    at,
                    Align2::RIGHT_CENTER,
                    format!("\u{d7}{}", toss.streak),
                    kit::mono_bold(places.label(places.pick(20.0, 15.0))),
                    draw::ink::CYAN,
                );
            }
        }
    }
}

/// The chips one by one, the higher ones over the lower.
fn paint(
    painter: &egui::Painter,
    toss: &Toss,
    set: Option<ChipSet>,
    small: bool,
    l: &Lies,
    base: Pos2,
    d: f32,
) {
    let n = toss.bodies.len().min(l.chips.len());
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        let high = |i: usize| toss.bodies[i].h + toss.bodies[i].rest * LIFT;
        high(a).total_cmp(&high(b))
    });
    for i in order {
        let b = &toss.bodies[i];
        let face = base + vec2(b.x * d, -(b.h + b.rest * LIFT) * d);
        let words = if i + 1 == n { l.words.as_str() } else { "" };
        let mut shapes = chips::pile(
            painter,
            set,
            face - vec2(0.0, chips::sits(1) * d / 100.0),
            d,
            small,
            &[l.chips[i]],
            words,
        );
        // Only the chip on the felt throws a shadow.
        if b.up || b.rest > 0.5 {
            let _ = shapes.remove(0);
        }
        // It tumbles end over end, and gives as it lands.
        let flip = b.turn.to_radians().cos().abs().max(0.25);
        let scale = vec2(1.0 + 0.1 * b.squash, flip * (1.0 - 0.2 * b.squash));
        draw::paint(
            painter,
            shapes,
            Xf {
                scale,
                angle: b.tilt.to_radians(),
                ..Xf::about(face)
            },
        );
    }
}

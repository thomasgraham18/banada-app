//! What from the Snow Market stands, sits or flies by the igloo on Home, but
//! for the string lights.

use std::{f64::consts::TAU, time::Duration};

use super::*;
use crate::games::market;

/// The kite is around here, and its peg here on the ground (scene units).
const KITE_PEG: f32 = 18.0;
/// The kite leans this far to each side, over this many seconds.
const SWAY: f32 = 0.06;
const SWAYS_EVERY: f64 = 5.0;

/// `igloo_at`: where the igloo was drawn; `left`: the scene's left edge;
/// `ground`: the line things stand on; `moves`: Windows wants movement.
pub(super) fn paint(ui: &egui::Ui, igloo: &IglooSave, igloo_at: Rect, left: f32, ground: f32, moves: bool) {
    let painter = ui.painter();
    let time = ui.input(|i| i.time);
    // Still, unless somebody is looking.
    let live = moves && ui.input(|i| i.focused);
    let places = market::ground_places(igloo);
    // Behind the things on the ground, which its line passes; but over a wide
    // one at the far left, where its peg is.
    let over = places.first().is_some_and(|(item, ..)| matches!(item, Item::FishingHole | Item::IceRink));
    let kite = || {
        let lean = if live {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(1.0 / 15.0));
            SWAY * (time * TAU / SWAYS_EVERY).sin() as f32
        } else {
            0.0
        };
        igloo_art::paint_kite(painter, pos2(left + KITE_PEG, ground), 1.0, lean);
    };
    if igloo.uses(Item::Kite) && !over {
        kite();
    }
    if igloo.uses(Item::PaperStar) {
        igloo_art::paint_paper_star(painter, igloo_at, 1.0);
    }
    for (item, x, down) in places {
        let foot = pos2(left + x, ground + down);
        if item == Item::Campfire && live {
            // Its flame has two shapes, changing twice a second.
            ui.ctx().request_repaint_after(Duration::from_secs_f64(0.5 - time % 0.5 + 0.001));
            igloo_art::paint_campfire(painter, foot, 1.0, (time * 2.0) as u64 % 2 == 1);
        } else {
            igloo_art::paint_corner(painter, item, foot, 1.0);
        }
    }
    if igloo.uses(Item::Kite) && over {
        kite();
    }
}

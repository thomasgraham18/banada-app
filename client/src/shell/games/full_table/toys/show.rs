//! Your stack on the felt: where it may lie, how it is drawn and how the
//! pointer plays with it.

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use banada_ui as kit;

use super::heap::Walls;
use super::stack::counts;
use crate::services::card_sounds::{self, Cue};
use crate::shell::games::full_table::{chips, draw, Places, Scene};

/// Your part of the felt, in the table's units: everything left of the bets and
/// the buttons, and across the top to your cards.
fn walls(places: &Places) -> Walls {
    let p = |big, little| places.pick(big, little);
    let left = places.cx - places.rx + 8.0;
    let foot = places.cy + places.ry - places.rim - 8.0;
    let top = places.yb + p(18.0, 14.0);
    let wide = places.cx - p(422.0, 264.0);
    let mut parts = vec![Rect::from_min_max(pos2(left, top), pos2(wide.max(left + 80.0), foot))];
    parts.push(Rect::from_min_max(pos2(left, top), pos2(places.cx - p(180.0, 130.0), places.spot - p(100.0, 80.0))));
    Walls { parts, tidy: wide.max(left + 80.0) }
}

/// Draw the stack worth `owns` table units and let it be played with. Called
/// right after the felt, so that everything on the table lies over it.
pub(in crate::shell::games) fn stack(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, owns: u64) {
    let (now, moves) = (scene.now(), scene.moves());
    let d = places.pick(66.0, 46.0) * 0.92;
    let heap = &mut scene.heap;
    heap.lay(&counts(owns), walls(places), d);
    if heap.chips() == 0 {
        return;
    }
    let to_units = |p: egui::Pos2| ((p - places.rect.min) / places.s).to_pos2();
    let pointer = ui.input(|i| i.pointer.latest_pos()).map(to_units);

    // Picking up: only a press on a chip takes the pointer.
    let mut over = false;
    if let Some(p) = pointer {
        over = heap.walls().parts.iter().any(|r| r.contains(p));
        if moves && (heap.held.is_some() || heap.pick(p).is_some()) {
            let at = Rect::from_center_size(places.at(p), vec2(4.0, 4.0));
            let response = ui.interact(at, ui.scope_id().with("stack"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
            if ui.input(|i| i.pointer.primary_pressed()) && (response.hovered() || response.is_pointer_button_down_on()) {
                heap.grab(p, now);
            }
        }
        heap.drag(p, now);
    }
    if heap.held.is_some() && !ui.input(|i| i.pointer.primary_down()) && heap.release(now) {
        card_sounds::play(Cue::Bet, now);
    }
    let dt = ui.input(|i| i.stable_dt).min(0.032);
    if heap.step(dt).is_some() {
        card_sounds::play(Cue::Bet, now);
    }
    if moves && (heap.held.is_some() || !heap.air.is_empty()) {
        ui.ctx().request_repaint();
    }

    // The walls, faintly, while you are at it.
    let painter = ui.painter().clone();
    if over || heap.held.is_some() || !heap.air.is_empty() {
        for part in &heap.walls().parts {
            painter.rect_stroke(places.area(*part), places.len(10.0), Stroke::new(1.0, draw::ink::VIOLET.gamma_multiply(0.3)), StrokeKind::Inside);
        }
    }

    let (d, lift) = (heap.d, heap.lift());
    let size = places.len(d);
    // One chip with its face's middle at `face`; only the lowest of a pile
    // throws a shadow.
    let chip = |colour: usize, face: egui::Pos2, shadow: bool| {
        let at = places.at(face) - vec2(0.0, chips::sits(1) * size / 100.0);
        let mut shapes = chips::pile(&painter, scene.look.chips, at, size, places.small, &[colour], "");
        if !shadow {
            let _ = shapes.remove(0);
        }
        painter.extend(shapes);
    };
    let mut order: Vec<usize> = (0..heap.piles.len()).collect();
    order.sort_by(|&a, &b| heap.piles[a].at.y.total_cmp(&heap.piles[b].at.y));
    let wound = heap.charged(now);
    // Chips just came home: the piles give a little hop.
    let hop = scene.flights.came_home(now).map_or(0.0, |t| (((now - t) / 0.3) as f32 * std::f32::consts::PI).sin() * d * 0.09);
    for i in order {
        let pile = &heap.piles[i];
        for (level, &colour) in pile.chips.iter().enumerate() {
            chip(colour, pile.at - vec2(0.0, level as f32 * lift + hop * (level > 0) as u8 as f32), level == 0);
        }
    }
    if let Some(held) = &heap.held {
        // Held still, it shivers, harder the longer you hold.
        let shake = (now * 45.0).sin() as f32 * wound * d * 0.07;
        for (level, &colour) in held.chips.iter().enumerate() {
            chip(colour, held.at + vec2(shake, -(level as f32) * lift), false);
        }
    }
    for c in &heap.air {
        chip(c.colour, c.at - vec2(0.0, c.h), false);
    }

    let corner = heap.walls().parts.first().map_or(pos2(0.0, 0.0), |r| r.min);
    let button = places.area(Rect::from_min_size(corner + vec2(4.0, 4.0), vec2(places.pick(84.0, 64.0), places.pick(26.0, 20.0))));
    let restack = ui.interact(button, ui.scope_id().with("restack"), Sense::click());
    let ink = if restack.hovered() { draw::ink::CYAN } else { draw::ink::MUTED };
    painter.rect_stroke(button, places.len(8.0), Stroke::new(1.0, ink), StrokeKind::Inside);
    painter.text(button.center(), Align2::CENTER_CENTER, "RESTACK", kit::mono_bold(places.label(places.pick(12.0, 9.0))), ink);
    if restack.clicked() {
        heap.restack();
        card_sounds::play(Cue::Bet, now);
    }
}

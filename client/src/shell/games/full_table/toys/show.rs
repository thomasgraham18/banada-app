//! Your stack on the felt: where it may lie, how it is drawn and how the
//! pointer plays with it.

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind};

use banada_ui as kit;

use super::edge;
use super::heap::{outline, Heap, Loose, Walls};
use super::stack::{counts, poker_counts, WORTH};
use crate::services::card_sounds::{self, Cue};
use crate::services::chip_sounds::{handled, Handling};
use crate::shell::games::full_table::{auras::Auras, chips, draw, ice, HandAt, Place, Places, Scene, Spot};
use banada_ui::chip_sets::ChipSet;

/// Your part of the felt, in the table's units: everything left of the bets and
/// the buttons, and across the top to your cards.
fn walls(places: &Places, friends: bool) -> Walls {
    if let Some(poker) = places.poker {
        let parts: Vec<Rect> = poker.felt.into_iter().flatten().collect();
        // Neat piles keep to the column; a tall table has none, only rows.
        let rights = parts.iter().map(|r| r.max.x);
        let tidy = if poker.tall { rights.fold(0.0, f32::max) } else { rights.fold(f32::MAX, f32::min) };
        let mut off: Vec<Rect> = parts.first().map(|r| restack_room(places, r.min)).into_iter().collect();
        if poker.tall {
            off.push(places.hands_key());
        }
        return Walls { parts, tidy, off, edge: edge(places), close: false, together: false };
    }
    let p = |big, little| places.pick(big, little);
    let left = places.cx - places.rx + 8.0;
    let foot = places.cy + places.ry - places.rim - 8.0;
    let top = places.yb + p(18.0, 14.0);
    let wide = places.cx - p(422.0, 264.0);
    // A very tall, narrow window has felt for one pile beside the bets: the
    // column stands there all the way up, two wide below the chips and keys,
    // as the drawing has it (#113).
    let under = places.rack + p(130.0, 92.0);
    let thin = wide - left < p(150.0, 110.0) && foot - under > p(90.0, 70.0);
    // A thin window that isn't very tall has no such column: then the strip of
    // felt under the big button is yours, all the way across.
    if thin && !places.tall() {
        let strip = Rect::from_min_max(pos2(left, under), pos2(places.cx + places.rx - 8.0, foot));
        return Walls {
            tidy: strip.max.x,
            parts: vec![strip],
            off: vec![restack_room(places, strip.min), tray(places)],
            close: !friends,
            together: friends,
            edge: edge(places),
        };
    }
    let mut parts = if thin {
        vec![Rect::from_min_max(pos2(left, top), pos2(left + p(120.0, 90.0), foot)), Rect::from_min_max(pos2(left, under), pos2(left + p(200.0, 150.0), foot))]
    } else {
        vec![
            Rect::from_min_max(pos2(left, top), pos2(wide.max(left + 80.0), foot)),
            Rect::from_min_max(pos2(left, top), pos2(places.cx - p(180.0, 130.0), places.spot - p(100.0, 80.0))),
        ]
    };
    // Among friends the rules and the far friend's cards fill its top: the
    // column, and Restack on it, start under that friend's name.
    if thin && friends {
        let far = places.seat(1).buddy.y + p(50.0, 38.0);
        parts[0].min.y = far.max(places.board_rect(true).bottom()) + 6.0;
    }
    let mut off = Vec::new();
    if friends {
        // The two friends on your side of the table, with their names, and
        // the React button.
        for i in 0..2 {
            // The buddy stands up from its feet, with room beside its hat
            // and tail.
            let foot = places.seat(i).buddy;
            off.push(Rect::from_min_max(
                foot - vec2(p(58.0, 40.0), p(104.0, 72.0)),
                foot + vec2(p(58.0, 40.0), p(50.0, 38.0)),
            ));
            // And their cards, with their ring under them.
            let seat = places.seat(i);
            let top = seat.cards - vec2(p(65.0, 46.0), p(20.0, 14.0));
            off.push(Rect::from_min_max(
                top,
                pos2(seat.chip.x + p(65.0, 46.0), seat.chip.y + p(30.0, 22.0)),
            ));
        }
        off.push(places.react().expand(places.pick(20.0, 12.0)));
    }
    // And the Restack button.
    off.push(restack_room(places, parts[0].min));
    // And the used cards' spot, with a full pile in it.
    off.push(tray(places));
    if !friends {
        // The left place's ring and the side bets round it.
        let (ring, r) = (places.ring(Place::Left), places.r);
        off.push(Rect::from_min_max(
            ring - vec2(r * 2.65, r * 2.3),
            ring + vec2(r * 2.65, r),
        ));
        // The left hand's cards: five of them, and split in two. (Three or four
        // splits reach over the whole column.)
        off.push(left_cards(places));
        // Its first arc's word lies out past that, and fire with it.
        let word = super::super::spot::name_box(places, ring, 0, "Pairs");
        off.push(word.expand2(vec2(places.pick(12.0, 8.0), places.pick(6.0, 4.0))));
    }
    let mut tidy = if thin { parts[1].max.x } else { wide.max(left + 80.0) };
    // A tall window leaves a column one pile wide beside the bets, and most of
    // it under the left hand's cards. Under the bets, the felt as far as the
    // chips and keys is yours too.
    if !thin && !friends && tidy - left < p(200.0, 150.0) {
        let keys = places.rack_buttons().iter().map(|k| k.left()).chain((0..places.chips).map(|i| places.rack_chip(i).x - places.rack_d / 2.0)).fold(f32::MAX, f32::min);
        let under = Rect::from_min_max(pos2(left, places.spot + places.r), pos2((keys - p(14.0, 10.0)).max(tidy), foot));
        tidy = under.max.x;
        parts.push(under);
    }
    // Among friends at a tall window the column is all but full of friends:
    // the top of the felt is yours too, as far as your own cards after a split.
    if !thin && friends && tidy - left < p(200.0, 190.0) {
        // No further in than the drawing lets them lie: never out in the
        // middle of the felt.
        parts[1].max.x = places.cx - p(300.0, 196.0);
        tidy = parts[1].max.x.max(tidy);
        off.push(own_cards(places));
        // But neat piles stand together: with room for five of them below the
        // far friend, none stands up beside Restack.
        let far = (0..2).map(|i| places.seat(i).buddy.y).fold(f32::MAX, f32::min);
        off.push(Rect::from_min_max(pos2(left, top), pos2(tidy, far)));
        let below = Walls { parts: parts.clone(), tidy, off: off.clone(), close: !friends, together: friends, edge: edge(places) };
        if Heap::holds(&below, chip_size(places, &below)) < 5 {
            off.pop();
        }
    }
    Walls {
        parts,
        tidy,
        off,
        close: !friends,
        together: friends,
        edge: edge(places),
    }
}

/// With nothing on the left place, the drawing's column: all the felt left of
/// its ring, from the near edge to the top, with Restack at the top. (It moves
/// out of the way again when a hand comes to lie there.)
fn column(places: &Places) -> Walls {
    let p = |big, little| places.pick(big, little);
    let left = places.cx - places.rx + 8.0;
    let foot = places.cy + places.ry - places.rim - 8.0;
    let top = places.yb + p(18.0, 14.0);
    let low = places.spot + p(14.0, 8.0);
    let (wide, high) = places.tall_stack();
    let ring = places.ring(Place::Left);
    let mut off = vec![restack_room(places, pos2(left, top)), tray(places), Rect::from_center_size(ring, vec2(places.r, places.r) * 2.3)];
    off.extend(places.rack_buttons().map(|key| key.expand(4.0)));
    Walls {
        // (The top one first: Restack stands in its corner.)
        parts: vec![Rect::from_min_max(pos2(left, top), pos2(high, low)), Rect::from_min_max(pos2(left, low), pos2(wide, foot))],
        tidy: high,
        off,
        close: true,
        together: false,
        edge: edge(places),
    }
}

/// All the felt a hand on the left place may lay its cards and total on.
fn left_cards(places: &Places) -> Rect {
    let mut all = Rect::NOTHING;
    for count in 1..=3u8 {
        for k in 1..=2u8 {
            for h in 0..k {
                let at = HandAt { place: Place::Left, h, k, places: count, count, i: h };
                for i in 0..5 {
                    all = all.union(places.card(at, 5, i));
                }
            }
        }
    }
    // Room for the total on the last card's corner, and between.
    all.expand2(vec2(places.pick(12.0, 8.0), places.pick(20.0, 14.0)))
}

/// All the felt your own hands at the friends' table may lie on, with their
/// totals: one hand, or split into four.
fn own_cards(places: &Places) -> Rect {
    let mut all = Rect::NOTHING;
    for k in 1..=4u8 {
        for h in 0..k {
            let at = HandAt { place: Place::Middle, h, k, places: 1, count: k, i: h };
            for i in 0..5 {
                all = all.union(places.card(at, 5, i));
            }
        }
    }
    all.expand2(vec2(places.pick(12.0, 8.0), places.pick(20.0, 14.0)))
}

/// The used cards' spot and what rises from it.
fn tray(places: &Places) -> Rect {
    let spot = super::super::sweep::spot(places);
    Rect::from_min_max(spot.min - vec2(0.0, 8.0), spot.max).expand(2.0)
}

/// The Restack button, in the top left of the stack's room at `corner`.
fn restack_key(places: &Places, corner: Pos2) -> Rect {
    Rect::from_min_size(corner + vec2(4.0, 4.0), vec2(places.pick(84.0, 64.0), places.pick(26.0, 20.0)))
}

/// What the piles leave to it.
fn restack_room(places: &Places, corner: Pos2) -> Rect {
    restack_key(places, corner).expand(4.0)
}

/// Where the Restack button lies, in points.
pub(in crate::shell::games::full_table) fn restack_area(places: &Places, walls: &Walls) -> Option<Rect> {
    walls.parts.first().map(|r| places.area(restack_key(places, r.min)))
}

/// The stack's fire rises over Restack: its word is written again on top.
pub(in crate::shell::games::full_table) fn restack_over(painter: &eframe::egui::Painter, places: &Places, walls: &Walls) {
    let Some(at) = restack_area(places, walls).map(|r| r.center()) else { return };
    let font = kit::mono_bold(places.label(places.pick(12.0, 9.0)));
    let write = |off: eframe::egui::Vec2, color| {
        painter.text(at + off, Align2::CENTER_CENTER, "RESTACK", font.clone(), color);
    };
    for k in 0..8 {
        write(eframe::egui::Vec2::angled(k as f32 * std::f32::consts::TAU / 8.0) * 1.6, draw::ink::GROUND);
    }
    write(eframe::egui::Vec2::ZERO, eframe::egui::Color32::WHITE);
}

/// The felt's own curve, a little inside its line.
fn edge(places: &Places) -> Vec<Pos2> {
    ice::long_outline(places, -6.0, 0.0)
}

/// A chip's width in your stack. A tall window can leave so little felt that
/// only a few full-size piles fit: then the chips are the small window's size,
/// and there are many more of them.
fn chip_size(places: &Places, room: &Walls) -> f32 {
    let full = places.pick(66.0, 46.0) * 0.92;
    // Friends leave less room: smaller chips, as the drawing has them, rather
    // than a handful of piles.
    if places.crowd {
        let mut d = full;
        for _ in 0..8 {
            if Heap::holds(room, d) >= 11 || d * 0.92 < full * 0.6 {
                break;
            }
            d *= 0.92;
        }
        return d;
    }
    let held = Heap::holds(room, full);
    if held >= 8 {
        return full;
    }
    // The first smaller size that holds more, and smaller still if that is
    // not yet a stack.
    let mut best = (held, full);
    for k in places.pick([0.7, 0.58], [0.82, 0.74]) {
        let less = (Heap::holds(room, full * k), full * k);
        if best.0 < 6 && less.0 > best.0 {
            best = less;
        }
    }
    best.1
}

/// Draw the stack worth `owns` table units and let it be played with. Called
/// right after the felt, so that everything on the table lies over it.
pub(in crate::shell::games) fn stack(
    ui: &mut egui::Ui,
    places: &Places,
    scene: &mut Scene,
    owns: u64,
    friends: bool,
) {
    play(ui, places, scene, owns, friends, false);
}

/// Poker's stack, worth `chips`. `ring_open`: it is your turn and you may
/// raise. Returns what of it was dropped into your ring, and from where: the
/// screen adds it to the raise, or says why not.
pub(in crate::shell::games) fn poker_stack(
    ui: &mut egui::Ui,
    places: &Places,
    scene: &mut Scene,
    chips: u64,
    ring_open: bool,
) -> Option<(u64, Spot)> {
    play(ui, places, scene, chips, false, ring_open)
}

fn play(
    ui: &mut egui::Ui,
    places: &Places,
    scene: &mut Scene,
    owns: u64,
    friends: bool,
    ring_open: bool,
) -> Option<(u64, Spot)> {
    let (now, moves) = (scene.now(), scene.moves());
    let poker = places.poker;
    let tall = scene.roomy && !friends && poker.is_none();
    let mut room = if tall { column(places) } else { walls(places, friends) };
    let row = scene.row.filter(|_| !tall && !friends && poker.is_none());
    room.off.extend(row);
    let column = (tall, row);
    let d = poker.map_or_else(|| chip_size(places, &room), |p| p.felt_d);
    // Once the chips are worth ten times as much, so is each of the stack's.
    let times = poker.map_or(1, |_| (scene.flights.values.first().copied().unwrap_or(5) / WORTH[0]).max(1));
    let heap = &mut scene.heap;
    let owns = match poker {
        Some(p) => {
            heap.high = 7;
            poker_counts(owns, if p.tall { 60 } else { 130 })
        }
        None => counts(owns / times),
    };
    // At another window size they are laid out anew: that isn't making way.
    let same_table = heap.walls.edge == room.edge;
    if heap.column != column && same_table && !heap.piles.is_empty() && moves {
        heap.shift(&owns, room, d);
    } else {
        heap.lay(&owns, room, d);
    }
    heap.column = column;
    heap.ring = poker.filter(|_| ring_open).map(|p| (p.ring, p.r));
    if heap.chips() == 0 {
        return None;
    }
    let mut given = None;
    let to_units = |p: egui::Pos2| ((p - places.rect.min) / places.s).to_pos2();
    let pointer = ui.input(|i| i.pointer.latest_pos()).map(to_units);

    // By the presses themselves and not by a widget: a chip in the air is
    // rarely where it was a frame ago, and a quick flick has left its chip
    // before the frame is drawn.
    let presses: Vec<egui::Pos2> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            })
            .collect()
    });
    // Keeping them up.
    let mut struck = false;
    if moves && !heap.air.is_empty() {
        for &p in &presses {
            if heap.hit(to_units(p)) {
                struck = true;
                handled(Handling::Hit, heap.streak as usize, 0.7);
            }
        }
    }

    // Picking up: only a press on a chip takes the pointer. Each pile has its
    // own widget, there before the pointer arrives, so that a click that moves
    // and presses at once still counts.
    if moves {
        let (d, lift) = (heap.d, heap.lift());
        let over = pointer.is_some_and(|p| heap.pick(p).is_some());
        for (i, pile) in heap.piles.iter().enumerate() {
            let high = pile.chips.len().saturating_sub(1) as f32 * lift;
            let area = Rect::from_min_max(
                pile.at - vec2(d * 0.48, high + d * 0.34),
                pile.at + vec2(d * 0.48, d * 0.34),
            );
            let response = ui.interact(
                places.area(area),
                ui.scope_id().with(("stack", i)),
                Sense::click_and_drag(),
            );
            if over {
                response.on_hover_cursor(CursorIcon::Grab);
            }
        }
        for &p in &presses {
            // Not through anything that lies over the table.
            let clear = ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id());
            // Restack is on top of what lies on it.
            let key = heap.walls().parts.first().is_some_and(|r| places.area(restack_key(places, r.min)).contains(p));
            if !struck && clear && !key && heap.grab(to_units(p), now) {
                handled(Handling::Pick, heap.held.as_ref().map_or(1, |h| h.chips.len()), 0.3);
            }
        }
    }
    // Escape, or another window: what you hold is put down where it is.
    if heap.held.is_some() {
        let away = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))));
        if away || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            heap.set_down();
        }
    }
    if let Some(p) = pointer {
        heap.drag(p, now);
    }
    // The mouse stays on what it holds: past the edge it is put back.
    let mut stopped = None;
    if heap.held.is_some() && ui.input(|i| i.pointer.primary_down()) {
        if let Some(stop) = heap.stop() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CursorPosition(places.at(stop)));
            heap.put_back(stop);
            stopped = Some(places.at(stop));
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    if heap.held.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        let at = heap.held.as_ref().map_or(pos2(0.0, 0.0), |h| h.at);
        // What was in your hand, and how you let it go.
        let charged = heap.charged(now);
        let (count, still, top, speed) = heap.held.as_ref().map_or((1, true, true, 0.0), |h| h.let_go());
        let flying = heap.air.len();
        if let Some(chips) = heap.give(now) {
            let worth = chips.iter().map(|&c| WORTH[c] * times).sum();
            given = Some((worth, Spot::Held(at.x.round() as i32, at.y.round() as i32)));
            card_sounds::play(Cue::Bet, now);
        } else if heap.release(now) {
            if still && top {
                handled(Handling::Toss, count, charged);
            } else if still {
                handled(Handling::Spill, count, charged);
            } else if heap.air.len() > flying {
                handled(Handling::Toss, count, speed / (heap.d * 12.0));
            } else {
                handled(Handling::Stack, count, speed / (heap.d * 12.0));
            }
        }
    }
    let dt = ui.input(|i| i.stable_dt).min(0.032);
    // The right button held: the pointer is a solid thing among the chips.
    // (A right click on a bet still takes a chip back, and on your buddy still
    // opens the emotes, which then lie over the table.)
    let right = ui.input(|i| i.events.iter().find_map(|e| match e {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, .. } => Some(*pos),
        _ => None,
    }));
    let ours = |p: egui::Pos2| ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id());
    if let Some(p) = right.filter(|&p| moves && ui.is_enabled() && ours(p)) {
        heap.solid = Some(to_units(p));
    }
    if let Some(last) = heap.solid {
        let now_at = ui.input(|i| i.pointer.latest_pos());
        if let Some(p) = now_at.filter(|&p| ours(p) && heap.held.is_none()) {
            let count = heap.shove(last, to_units(p), dt);
            heap.solid = Some(to_units(p));
            if count > 0 {
                handled(if count > 1 { Handling::Spill } else { Handling::Stack }, count, 0.5);
            }
        }
        if !ui.input(|i| i.pointer.secondary_down()) {
            heap.solid = None;
        }
    }
    if let Some(hard) = heap.step(dt) {
        handled(Handling::Land, 1, hard);
    }
    if moves && (heap.held.is_some() || !heap.air.is_empty() || !heap.homing.is_empty() || !heap.fading.is_empty()) {
        ui.ctx().request_repaint();
    }

    // The edge of your felt is never seen: only the spot a chip hits lights
    // up, and fades.
    let painter = ui.painter().clone();
    for (at, fast) in heap.take_bumps() {
        edge::hit(&mut heap.glows, at, (fast / edge::HARDEST).min(1.0), now, heap.d);
    }
    if !heap.glows.is_empty() {
        let walls = heap.walls();
        let mut line = outline(&walls.parts, 12.0, heap.d * 0.08);
        // It follows the table round its corners.
        for p in &mut line {
            *p = walls.on_felt(*p, 0.0, 0.0);
        }
        let d = heap.d;
        edge::paint(&painter, places, &line, &mut heap.glows, d, now);
        ui.ctx().request_repaint();
    }

    let (d, lift) = (heap.d, heap.lift());
    let size = places.len(d);
    let set = scene.look.chips;
    let auras = &mut scene.auras;
    // How much of a chip that fades is still seen.
    let seen = std::cell::Cell::new(1.0);
    let mut chip = |colour: usize, face: egui::Pos2, shadow: bool, turn: f32| {
        let mut painter = painter.clone();
        painter.multiply_opacity(seen.get());
        one_chip(&painter, places, set, auras, size, colour, face, shadow, turn)
    };
    let mut order: Vec<usize> = (0..heap.piles.len()).collect();
    order.sort_by(|&a, &b| heap.piles[a].at.y.total_cmp(&heap.piles[b].at.y));
    let wound = heap.charged(now);
    // Chips just came home: the piles give a little hop.
    let hop = scene.flights.came_home(now).map_or(0.0, |t| {
        (((now - t) / 0.3) as f32 * std::f32::consts::PI).sin() * d * 0.09
    });
    // Those going home are drawn last: they fly over the rest.
    let going = |i: usize, level: usize| heap.homing.iter().any(|c| c.pile == i && c.level == level);
    for &i in &order {
        let pile = &heap.piles[i];
        for (level, &colour) in pile.chips.iter().enumerate() {
            if !going(i, level) {
                chip(
                    colour,
                    pile.at - vec2(0.0, level as f32 * lift + hop * (level > 0) as u8 as f32),
                    level == 0,
                    0.0,
                );
            }
        }
    }
    for &(colour, face, gone, lowest) in &heap.fading {
        seen.set(1.0 - gone);
        chip(colour, face, lowest, 0.0);
    }
    for c in &heap.homing {
        // A chip that isn't there is not drawn: never a reason to close the game.
        let Some(&colour) = heap.piles.get(c.pile).and_then(|p| p.chips.get(c.level)) else { continue };
        seen.set(if c.fresh { c.t.clamp(0.0, 1.0) } else { 1.0 });
        chip(colour, heap.drawn(c.pile, c.level), (c.t <= 0.0 || c.fresh) && c.level == 0, 0.0);
    }
    seen.set(1.0);
    // Poker draws these at the end of the frame, over the cards.
    if poker.is_none() {
        in_air(heap, wound, now, places, &painter, set, size, &mut chip);
    }

    // The count, from three in a row, beside the chip that is highest up.
    if heap.streak >= 3 {
        if let Some(c) = heap.air.iter().filter(|c| c.counted).max_by(|a, b| a.h.total_cmp(&b.h)) {
            // Beside it or over it: on the felt and on no chip.
            let (mid, side) = count_spot(heap, c, heap.side);
            heap.side = side;
            painter.text(
                places.at(mid),
                Align2::CENTER_CENTER,
                format!("\u{d7}{}", heap.streak),
                kit::mono_bold(places.label(places.pick(20.0, 15.0))),
                draw::ink::CYAN,
            );
        }
    }

    let corner = heap.walls().parts.first().map_or(pos2(0.0, 0.0), |r| r.min);
    let button = places.area(restack_key(places, corner));
    let restack = ui.interact(button, ui.scope_id().with("restack"), Sense::click());
    let ink = if restack.hovered() {
        draw::ink::CYAN
    } else {
        draw::ink::MUTED
    };
    // Its own ground: it reads on top of chips that lie there.
    painter.rect_filled(button, places.len(8.0), draw::ink::GROUND.gamma_multiply(0.9));
    painter.rect_stroke(
        button,
        places.len(8.0),
        Stroke::new(1.0, ink),
        StrokeKind::Inside,
    );
    painter.text(
        button.center(),
        Align2::CENTER_CENTER,
        "RESTACK",
        kit::mono_bold(places.label(places.pick(12.0, 9.0))),
        ink,
    );
    if restack.clicked() {
        let count = heap.chips();
        heap.send_home();
        handled(Handling::Stack, count, 0.4);
        ui.ctx().request_repaint();
    }
    if let Some(at) = stopped {
        kit::cursor::held_at(ui.ctx(), at);
    }
    given
}

/// One chip with its face's middle at `face` (units), `size` points across;
/// only the lowest of a pile throws a shadow. `turn`: how far over it is, in
/// degrees. It tumbles end over end.
#[allow(clippy::too_many_arguments)]
fn one_chip(painter: &egui::Painter, places: &Places, set: Option<ChipSet>, auras: &mut Auras, size: f32, colour: usize, face: egui::Pos2, shadow: bool, turn: f32) {
    let face = places.at(face);
    let face = face - vec2(0.0, auras.hop(face, size));
    auras.chip(face, size, chips::lift(1) * size / 100.0);
    let at = face - vec2(0.0, chips::sits(1) * size / 100.0);
    let mut shapes = chips::pile(painter, set, at, size, places.small, &[colour], "");
    if !shadow {
        let _ = shapes.remove(0);
    }
    let flip = turn.to_radians().cos().abs().max(0.25);
    draw::paint(painter, shapes, draw::Xf { scale: vec2(1.0, flip), ..draw::Xf::about(face) });
}

/// The chips in your fingers and in the air. What flies has its shadow on the
/// felt under it: the felt is down, not the bottom of the screen.
#[allow(clippy::too_many_arguments)]
fn in_air(heap: &Heap, wound: f32, now: f64, places: &Places, painter: &egui::Painter, set: Option<ChipSet>, size: f32, chip: &mut impl FnMut(usize, egui::Pos2, bool, f32)) {
    let (d, lift) = (heap.d, heap.lift());
    if let Some(held) = &heap.held {
        // Held still, it shivers, harder the longer you hold.
        let shake = (now * 45.0).sin() as f32 * wound * d * 0.07;
        for (level, &colour) in held.chips.iter().enumerate() {
            chip(colour, held.at + vec2(shake, -(level as f32) * lift), false, 0.0);
        }
    }
    for c in &heap.air {
        let up = (c.h / (d * 2.5)).clamp(0.0, 1.0);
        let under = places.at(c.at + vec2(0.0, d * 0.09));
        let wide = size * 0.5 * (1.0 - 0.35 * up);
        painter.add(egui::Shape::ellipse_filled(under, vec2(wide, wide * 0.72), egui::Color32::from_black_alpha((120.0 - 70.0 * up) as u8)));
    }
    for c in &heap.air {
        if c.stand > 0.0 {
            on_edge(heap, painter, places, set, size, c);
        } else {
            chip(c.colour, heap.shown(c), false, c.turn);
        }
    }
}

/// A chip up on its edge, `stand` of the way upright, rolling: round, turning
/// with the way it has gone, and thin where it runs towards you or away.
fn on_edge(heap: &Heap, painter: &egui::Painter, places: &Places, set: Option<ChipSet>, size: f32, c: &Loose) {
    let up = c.stand.clamp(0.0, 1.0);
    let towards = c.speed().normalized().x.abs().max(0.28);
    let scale = vec2(1.0 - up * (1.0 - towards), 0.71 + 0.29 * up);
    let middle = places.at(heap.raised(c.at, heap.d * 0.42 * up));
    let (sin, cos) = c.roll.sin_cos();
    let face = chips::face(painter, set, egui::Pos2::ZERO, size * 0.96, c.colour, "");
    let meshes = draw::tessellate(painter, face);
    // Its thickness: the face again, darker, a step behind.
    let thick = vec2(size * 0.1 * (1.0 - scale.x + 0.3), 0.0) * up;
    for (back, light) in [(thick, 0.45), (vec2(0.0, 0.0), 1.0)] {
        for mesh in &meshes {
            let mut mesh = mesh.clone();
            for v in &mut mesh.vertices {
                let p = v.pos.to_vec2();
                v.pos = middle + back + vec2(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * scale;
                v.color = v.color.gamma_multiply(light).to_opaque();
            }
            painter.add(egui::Shape::Mesh(std::sync::Arc::new(mesh)));
        }
    }
}

/// What `in_air` draws, at the end of a poker table's frame.
pub(in crate::shell::games::full_table) fn loose(painter: &egui::Painter, places: &Places, scene: &mut Scene) {
    let (now, set) = (scene.now(), scene.look.chips);
    let (heap, auras) = (&scene.heap, &mut scene.auras);
    let size = places.len(heap.d);
    in_air(heap, heap.charged(now), now, places, painter, set, size, &mut |colour, face, shadow, turn| one_chip(painter, places, set, auras, size, colour, face, shadow, turn));
}

/// Where the count of hits stands beside the chip `c` (units), and which of
/// its places that is. It stays in the `last` one for as long as that is clear,
/// so that it does not hop about.
fn count_spot(heap: &Heap, c: &Loose, last: usize) -> (egui::Pos2, usize) {
    let (d, lift) = (heap.d, heap.lift());
    let at = heap.shown(c);
    let spots = [vec2(-1.25, 0.0), vec2(1.25, 0.0), vec2(0.0, -0.85), vec2(0.0, -1.7)].map(|v| at + v * d);
    let half = vec2(0.55, 0.22) * d;
    let clear = |mid: egui::Pos2| {
        let words = Rect::from_center_size(mid, half * 2.0);
        let felt = heap.walls();
        let inside = [words.left_center(), words.right_center(), words.center_top()].into_iter().all(|p| felt.on_felt(p, 0.0, 0.0).distance(p) < 0.5);
        let chip = |face: egui::Pos2, high: f32| Rect::from_min_max(face - vec2(d * 0.48, high + d * 0.34), face + vec2(d * 0.48, d * 0.34));
        let piles = heap.piles.iter().any(|p| words.intersects(chip(p.at, p.chips.len().saturating_sub(1) as f32 * lift)));
        let flying = heap.air.iter().any(|a| words.intersects(chip(heap.shown(a), 0.0)));
        inside && !piles && !flying
    };
    let side = std::iter::once(last).chain(0..spots.len()).find(|&i| clear(spots[i])).unwrap_or(2);
    (spots[side], side)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, PointerButton};

    use super::*;

    /// Every chip's face, side and shadow against the table's real curve. The
    /// curve is convex: what lies between a pile's lowest chip and its top one
    /// is inside when those two are. `flying`: only what is in the air.
    fn over_the_rim(heap: &crate::shell::games::full_table::toys::heap::Heap, felt: &[Pos2], flying: bool) -> Option<(Pos2, f32)> {
        let (d, lift) = (heap.d, heap.lift());
        let out = |p: Pos2| {
            (0..felt.len()).any(|i| {
                let (a, b) = (felt[i], felt[(i + 1) % felt.len()]);
                let along = b - a;
                along.length_sq() > 1e-6 && (along.x * (p.y - a.y) - along.y * (p.x - a.x)) / along.length() < -0.1
            })
        };
        let chip = |face: Pos2| {
            (0..24).find_map(|i| {
                let (s, c) = (i as f32 * 15.0).to_radians().sin_cos();
                let top = face + vec2(c * d * 0.48, s * d * 0.34);
                let shadow = face + vec2(c * d * 0.51, d * 0.09 + s * d * 0.37);
                [top, shadow].into_iter().find(|&p| out(p))
            })
        };
        let resting = heap.piles.iter().filter(|_| !flying).flat_map(|p| [0, p.chips.len() - 1].map(|n| (p.at, n as f32 * lift)));
        let held = heap.held.iter().flat_map(|h| [0, h.chips.len() - 1].map(|n| (h.at, n as f32 * lift)));
        let air = heap.air.iter().map(|c| (heap.shown(c), 0.0));
        resting.chain(held).chain(air).find_map(|(at, high)| chip(at - vec2(0.0, high)).map(|p| (p, high)))
    }

    /// "If I explode a pile, it should not fall back nicely into a pile":
    /// at every table and window, not one chip of a burst comes to lie on
    /// another.
    #[test]
    fn a_burst_pile_never_lands_as_a_stack() {
        for (w, h) in [(960.0, 625.0), (1280.0, 765.0), (1920.0, 1045.0)] {
            let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0));
            for (table, places, friends, tall) in [("solo", Places::long(room), false, false), ("tall stack", Places::long(room), false, true), ("friends", Places::friends(room), true, false), ("poker", Places::poker(room), false, false)] {
                let room = if tall { column(&places) } else { walls(&places, friends) };
                let d = places.poker.map_or_else(|| chip_size(&places, &room), |p| p.felt_d);
                let mut runs = 0;
                let mut heap = Heap::default();
                heap.lay(&[(0, 40), (1, 30), (2, 20)], room.clone(), d);
                for k in 0..200 {
                    heap.restack();
                    let i = k % heap.piles.len();
                    let p = heap.piles[i].clone();
                    if p.chips.len() < 6 || heap.pick(p.at + vec2(0.0, d * 0.3)) != Some((i, 0)) { continue; }
                    let before: Vec<Pos2> = heap.piles.iter().map(|q| q.at).collect();
                    assert!(heap.grab(p.at + vec2(0.0, d * 0.3), 0.0));
                    heap.release(if k % 2 == 0 { 0.1 } else { 9.0 });
                    assert_eq!(heap.air.len(), p.chips.len());
                    let mut f = 0;
                    while !heap.air.is_empty() && f < 900 { heap.step(1.0 / 60.0); f += 1; }
                    let new: Vec<_> = heap.piles.iter().filter(|q| q.at == p.at || !before.contains(&q.at)).collect();
                    let top = new.iter().map(|q| q.chips.len()).max().unwrap_or(0);
                    assert_eq!(top, 1, "{w}x{h} {table}, burst {k} of {} chips", p.chips.len());
                    runs += 1;
                }
                assert!(runs > 20, "{w}x{h} {table}: only {runs} bursts");
            }
        }
    }

    #[test]
    fn no_pile_lies_on_the_restack_button() {
        let sizes = [(960.0, 660.0), (1280.0, 720.0), (1280.0, 800.0), (1366.0, 768.0), (1600.0, 900.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0), (960.0, 1200.0), (1240.0, 1000.0)];
        let mut found = Vec::new();
        for (w, h) in sizes {
            for friends in [false, true] {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0));
                let places = if friends { Places::friends(rect) } else { Places::long(rect) };
                let d = chip_size(&places, &walls(&places, friends));
                for owns in [40, 600, 5_000, 40_000, 1_000_000] {
                    let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                    let room = walls(&places, friends);
                    let key = restack_key(&places, room.parts[0].min);
                    heap.lay(&counts(owns), room, d);
                    let lift = heap.lift();
                    for pile in &heap.piles {
                        let top = pile.at.y - (pile.chips.len() - 1) as f32 * lift - d * 0.34;
                        let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.51, top), pos2(pile.at.x + d * 0.51, pile.at.y + d * 0.46));
                        if covers.intersects(key) {
                            found.push(format!("{w}x{h} friends {friends} owning {owns}: {covers:?} on {key:?}"));
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// However your chips change, no three piles side by side look the same.
    #[test]
    fn no_row_of_one_colour_after_any_change() {
        let sizes = [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0), (700.0, 1100.0), (1000.0, 1400.0), (1240.0, 1000.0)];
        let mut found = Vec::new();
        for (w, h) in sizes {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0));
            for table in ["poker", "alone", "friends"] {
                let places = match table {
                    "poker" => Places::poker(rect),
                    "alone" => Places::long(rect),
                    _ => Places::friends(rect),
                };
                let d = places.poker.map_or_else(|| chip_size(&places, &walls(&places, table == "friends")), |p| p.felt_d);
                let owns = |chips: u64| match places.poker {
                    Some(p) => poker_counts(chips, if p.tall { 60 } else { 130 }),
                    None => counts(chips),
                };
                let room = || walls(&places, table == "friends");
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                heap.high = if places.poker.is_some() { 7 } else { 0 };
                let changes = [3_950, 3_650, 3_950, 980, 860, 980, 1_340, 40, 6_000, 5, 2_000, 700, 1_000, 600, 40_000, 39_000, 5_000];
                for (n, chips) in changes.into_iter().enumerate() {
                    heap.lay(&owns(chips), room(), d);
                    // (What you have moved about stays as you have it.)
                    if !heap.messed() && heap.rows_of_one_colour() > 0 {
                        found.push(format!("{w}x{h} {table}, change {n} to {chips}: {:?}", heap.piles));
                    }
                    // A chip taken off a pile and put back: from now on the
                    // piles stay where they are and only the change moves.
                    let pile = &heap.piles[n % heap.piles.len()];
                    let top = pile.at - vec2(0.0, (pile.chips.len() - 1) as f32 * heap.lift());
                    let back = pile.at;
                    if heap.grab(top, 0.0) {
                        heap.drag(top + vec2(d, 0.0), 1.0);
                        heap.drag(back, 2.0);
                        heap.release(3.0);
                    }
                    if n % 6 == 5 {
                        heap.restack();
                        if heap.rows_of_one_colour() + heap.hidden_piles() > 0 {
                            found.push(format!("{w}x{h} {table}, restacked at {chips}: {:?}", heap.piles));
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "{} times\n{}", found.len(), found.join("\n"));
    }

    /// "There is a border I'm hitting here": wherever a whole chip fits on
    /// your felt, a held one goes there with no stop, at every window size and
    /// at each table.
    #[test]
    fn a_chip_dragged_all_over_your_felt_meets_no_wall_inside_it() {
        for (w, h) in [(960.0, 625.0), (1280.0, 765.0), (1366.0, 733.0), (1720.0, 1265.0), (1920.0, 1045.0), (3440.0, 1405.0)] {
            let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0));
            let tables = [("solo", Places::long(room), false, false), ("tall stack", Places::long(room), false, true), ("friends", Places::friends(room), true, false), ("poker", Places::poker(room), false, false)];
            for (table, places, friends, tall) in tables {
                let room = if tall { column(&places) } else { walls(&places, friends) };
                let d = places.poker.map_or_else(|| chip_size(&places, &room), |p| p.felt_d);
                let fits = |q: Pos2| {
                    let chip = Rect::from_min_max(q - vec2(d * 0.5, d * 0.38), q + vec2(d * 0.5, d * 0.4));
                    let held = (0..=8).all(|i| (0..=8).all(|j| {
                        let c = chip.min + vec2(chip.width() * i as f32 / 8.0, chip.height() * j as f32 / 8.0);
                        room.parts.iter().any(|r| r.expand(0.01).contains(c))
                    }));
                    held && room.on_felt(q, d, 0.0).distance(q) < 0.01
                };
                let all = room.parts.iter().fold(Rect::NOTHING, |a, b| a.union(*b));
                let (mut stops, mut tried) = (Vec::new(), 0);
                let mut y = all.top();
                while y < all.bottom() {
                    let mut x = all.left();
                    while x < all.right() {
                        let q = pos2(x, y);
                        if fits(q) {
                            tried += 1;
                            if room.inside(q, d, 0.0).distance(q) > 0.5 {
                                stops.push(q);
                            }
                        }
                        x += 3.0;
                    }
                    y += 2.0;
                }
                assert!(tried > 50 && stops.is_empty(), "{w}x{h} {table}: {} of {tried}, {:?}", stops.len(), stops.first());
            }
        }
    }

    #[test]
    fn no_pile_lies_on_the_used_cards() {
        let mut found = Vec::new();
        for w in (830..3500).step_by(30) {
            for h in (600..1500).step_by(20) {
                for friends in [false, true] {
                    let rect = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32 - 36.0));
                    let places = if friends { Places::friends(rect) } else { Places::long(rect) };
                    let d = chip_size(&places, &walls(&places, friends));
                    let used = crate::shell::games::full_table::sweep::covered(&places);
                    for owns in [600, 40_000, 1_000_000] {
                        let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                        heap.lay(&counts(owns), walls(&places, friends), d);
                        let lift = heap.lift();
                        for pile in &heap.piles {
                            let top = pile.at.y - (pile.chips.len() - 1) as f32 * lift - d * 0.34;
                            let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.51, top), pos2(pile.at.x + d * 0.51, pile.at.y + d * 0.46));
                            if covers.intersects(used) {
                                found.push(format!("{w}x{h} friends {friends} owning {owns}: {covers:?} on {used:?}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "{} {}", found.len(), found[..found.len().min(10)].join("\n"));
    }

    /// A million shells is a massive stack at every window, and among friends
    /// none of it lies on your own cards.
    #[test]
    fn a_big_stack_is_many_piles_at_every_window() {
        for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1280.0, 960.0), (1366.0, 768.0), (1600.0, 1000.0), (1600.0, 1200.0), (1720.0, 1300.0), (2560.0, 1440.0)] {
            for friends in [false, true] {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0));
                let places = if friends { Places::friends(rect) } else { Places::long(rect) };
                let d = chip_size(&places, &walls(&places, friends));
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                heap.lay(&counts(1_000_000), walls(&places, friends), d);
                assert!(heap.piles.len() >= 5, "{w}x{h} friends {friends}: {}", heap.piles.len());
                if !friends {
                    continue;
                }
                let lift = heap.lift();
                for pile in &heap.piles {
                    let top = pile.at.y - (pile.chips.len() - 1) as f32 * lift - d * 0.34;
                    let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.48, top), pos2(pile.at.x + d * 0.48, pile.at.y + d * 0.34));
                    for k in 1..=4u8 {
                        for hand in 0..k {
                            let at = HandAt { place: Place::Middle, h: hand, k, places: 1, count: k, i: hand };
                            for i in 0..5 {
                                let card = places.card(at, 5, i);
                                assert!(!covers.intersects(card), "{w}x{h}: {covers:?} on your card {card:?} of {k} hands");
                            }
                        }
                    }
                }
            }
        }
    }

    /// The words round a bet stand clear of your stack, at every place.
    #[test]
    fn no_pile_lies_on_a_side_bets_name() {
        use crate::shell::games::full_table::{spot, Place};
        let mut found = Vec::new();
        for (w, h) in [(960.0, 660.0), (1280.0, 720.0), (1280.0, 800.0), (1366.0, 768.0), (1600.0, 900.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let d = chip_size(&places, &walls(&places, false));
            for owns in [40, 600, 5_000, 40_000, 1_000_000] {
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                heap.lay(&counts(owns), walls(&places, false), d);
                let lift = heap.lift();
                for pile in &heap.piles {
                    let top = pile.at.y - (pile.chips.len() - 1) as f32 * lift - d * 0.34;
                    let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.51, top), pos2(pile.at.x + d * 0.51, pile.at.y + d * 0.46));
                    for place in [Place::Left, Place::Middle, Place::Right] {
                        for (i, name) in ["Pairs", "21+3", "Bounty"].into_iter().enumerate() {
                            let said = spot::name_box(&places, places.ring(place), i, name);
                            if covers.intersects(said) {
                                found.push(format!("{w}x{h} owning {owns}: {covers:?} on {place:?} {name} {said:?}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn no_pile_lies_on_the_left_hands_cards_and_no_row_is_missing() {
        let mut found = Vec::new();
        for (w, h) in [(960.0, 660.0), (1000.0, 1000.0), (1280.0, 720.0), (1280.0, 960.0), (1366.0, 768.0), (1600.0, 1000.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let d = chip_size(&places, &walls(&places, false));
            for owns in [1_000, 1_000_000, 1_000_000_000_000u64] {
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                heap.lay(&counts(owns), walls(&places, false), d);
                let lift = heap.lift();
                assert!(!heap.piles.is_empty(), "{w}x{h} {owns}");
                for pile in &heap.piles {
                    let top = pile.at.y - (pile.chips.len() - 1) as f32 * lift - d * 0.34;
                    let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.48, top), pos2(pile.at.x + d * 0.48, pile.at.y + d * 0.34));
                    for k in 1..=2u8 {
                        for hand in 0..k {
                            let at = HandAt { place: Place::Left, h: hand, k, places: 1, count: 1, i: hand };
                            for i in 0..5 {
                                let card = places.card(at, 5, i);
                                if covers.intersects(card) {
                                    found.push(format!("{w}x{h} owning {owns}: {covers:?} on a card {card:?} of {k} hands"));
                                }
                            }
                        }
                    }
                }
                let mut rows: Vec<f32> = heap.piles.iter().map(|p| p.at.y).collect();
                rows.sort_by(f32::total_cmp);
                rows.dedup_by(|a, b| (*a - *b).abs() < 1.0);
                for two in rows.windows(2) {
                    // A word may stand between two rows; a whole pile's room may not.
                    if two[1] - two[0] > d * 2.3 {
                        found.push(format!("{w}x{h} owning {owns}: a hole from {} to {}, d {d}, {} piles", two[0], two[1], heap.piles.len()));
                    }
                }
                
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// Every state the stack is re-laid in: a bet, a win, a loss, Restack.
    #[test]
    fn no_pile_hides_a_shorter_one_and_none_stands_alone() {
        let mut found = Vec::new();
        for (w, h) in [(960.0, 660.0), (1000.0, 1000.0), (1280.0, 720.0), (1280.0, 960.0), (1366.0, 768.0), (1600.0, 1000.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            for friends in [false, true] {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0));
                let places = if friends { Places::friends(rect) } else { Places::long(rect) };
                let d = places.pick(66.0, 46.0) * 0.92;
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                for owns in [1_000, 1_185_561, 1_185_761, 1_185_861, 1_190_000, 2_400_000, 1_000_000_000_000] {
                    heap.lay(&counts(owns), walls(&places, friends), d);
                    let case = format!("{w}x{h} friends {friends} owning {owns}");
                    for a in &heap.piles {
                        // In front of another: below it, and over it.
                        for b in &heap.piles {
                            let below = a.at.y - b.at.y;
                            if (a.at.x - b.at.x).abs() < d * 0.8 && below > 1.0 && below < d * 1.6 && a.chips.len() > b.chips.len() + 2 {
                                found.push(format!("{case}: {} at {:?} hides {} at {:?}", a.chips.len(), a.at, b.chips.len(), b.at));
                            }
                        }
                        if friends && heap.piles.len() > 1 && !heap.piles.iter().any(|b| b.at != a.at && b.at.distance(a.at) < d * 2.2) {
                            found.push(format!("{case}: alone at {:?}", a.at));
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// With nothing on the left, the stack stands up the side as drawn (#92,
    /// #113): it reaches the upper half, and leaves Restack, the keys and the
    /// ring clear.
    #[test]
    fn a_free_left_side_is_a_tall_column() {
        for (w, h) in [(960.0, 660.0), (960.0, 1300.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let room = column(&places);
            let d = chip_size(&places, &room);
            let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
            heap.lay(&counts(30_000), column(&places), d);
            let top = heap.piles.iter().map(|p| p.at.y).fold(f32::MAX, f32::min);
            let foot = places.cy + places.ry - places.rim;
            assert!(heap.piles.len() >= 8 && top < places.yb + (foot - places.yb) * 0.55, "{w}x{h}: {} piles up to {top}", heap.piles.len());
            for pile in &heap.piles {
                let face = Rect::from_center_size(pile.at, vec2(d * 0.9, d * 0.6));
                for over in &room.off {
                    assert!(!over.intersects(face), "{w}x{h}: {face:?} on {over:?}");
                }
            }
        }
    }

    #[test]
    fn among_friends_your_piles_stand_together() {
        for (w, h) in [(960.0, 660.0), (1366.0, 768.0)] {
            let places = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
            heap.lay(&counts(1_185_561), walls(&places, true), places.pick(66.0, 46.0) * 0.92);
            let row = heap.piles.iter().map(|p| heap.piles.iter().filter(|q| (q.at.y - p.at.y).abs() < 1.0).count()).max().unwrap_or(0);
            assert!(row >= 3, "{w}x{h}: {:?}", heap.piles.iter().map(|p| p.at).collect::<Vec<_>>());
        }
    }

    /// Nor the rules, nor React.
    #[test]
    fn no_friends_cards_lie_on_restack() {
        for w in (960..=3440).step_by(80) {
            for h in (660..=1920).step_by(60) {
                let places = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32 - 36.0)));
                let key = restack_key(&places, walls(&places, true).parts[0].min);
                for i in 0..2 {
                    let (seat, half) = (places.seat(i), places.pick(65.0, 46.0));
                    let cards = Rect::from_min_max(seat.cards - vec2(half, places.pick(20.0, 14.0)), seat.chip + vec2(half, places.pick(30.0, 22.0)));
                    assert!(!key.intersects(cards), "{w}x{h}: Restack {key:?} under friend {i}'s cards {cards:?}");
                }
                for other in [places.board_rect(true), places.react()] {
                    assert!(!key.intersects(other), "{w}x{h}: Restack {key:?} on {other:?}");
                }
            }
        }
    }

    /// None stands off by itself beside a friend.
    #[test]
    fn among_friends_all_your_piles_are_one_group() {
        for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0), (960.0, 1300.0)] {
            let places = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let room = walls(&places, true);
            let d = chip_size(&places, &room);
            for owns in [600, 9_280, 1_185_561] {
                let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                heap.lay(&counts(owns), room.clone(), d);
                let at: Vec<Pos2> = heap.piles.iter().map(|p| p.at).collect();
                let mut group = vec![at[0]];
                while let Some(&next) = at.iter().find(|p| !group.contains(p) && group.iter().any(|g| g.distance(**p) < d * 2.0)) {
                    group.push(next);
                }
                assert_eq!(group.len(), at.len(), "{w}x{h}, {owns}: {at:?}");
            }
        }
    }

    #[test]
    fn no_chip_of_your_stack_crosses_the_rim() {
        for (w, h) in [(960.0, 660.0), (1280.0, 720.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            for friends in [false, true] {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0));
                let places = if friends { Places::friends(rect) } else { Places::long(rect) };
                let felt = ice::long_outline(&places, 0.0, 0.0);
                let d = places.pick(66.0, 46.0) * 0.92;
                for owns in [40, 600, 5_000, 40_000] {
                    let case = format!("{w}x{h} friends {friends} owning {owns}");
                    let mut heap = crate::shell::games::full_table::toys::heap::Heap::default();
                    heap.lay(&counts(owns), walls(&places, friends), d);
                    assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: laid out");
                    // Dragged far past each corner and side, then put down.
                    let far = [(-4000.0, 4000.0), (-4000.0, -4000.0), (-4000.0, 300.0), (300.0, 4000.0), (4000.0, 4000.0)];
                    for (round, (x, y)) in far.into_iter().enumerate() {
                        let at = heap.piles[round % heap.piles.len()].at;
                        assert!(heap.grab(at, 0.0), "{case}");
                        heap.drag(pos2(x, y), 1.0);
                        assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: held {x} {y}");
                        heap.release(2.0);
                        assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: put down {x} {y}");
                    }
                    // Winnings and losses on piles left by the edge.
                    for more in [owns * 2, owns / 2 + 5, owns] {
                        heap.lay(&counts(more), walls(&places, friends), d);
                        assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: now {more}");
                    }
                    // Flipped, spilled and thrown, every frame of the way.
                    heap.restack();
                    for round in 0..12 {
                        let pile = heap.piles[round % heap.piles.len()].clone();
                        let top = pile.at - vec2(0.0, (pile.chips.len() - 1) as f32 * heap.lift());
                        let press = if round % 3 == 1 { pile.at + vec2(0.0, d * 0.25) } else { top };
                        assert!(heap.grab(press, 0.0), "{case}");
                        if round % 3 == 2 {
                            heap.drag(press + vec2(-400.0, 300.0), 0.02);
                            heap.release(0.03);
                        } else {
                            heap.release(3.0);
                        }
                        for frame in 0..600 {
                            heap.step(1.0 / 60.0);
                            assert_eq!(over_the_rim(&heap, &felt, true), None, "{case}: toss {round} frame {frame}");
                            if heap.air.is_empty() {
                                break;
                            }
                        }
                        assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: toss {round} landed");
                    }
                }
            }
        }
    }

    #[test]
    fn the_count_stands_on_no_chip_and_on_the_felt() {
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let mut heap = Heap::default();
        let d = 60.0;
        heap.lay(&counts(5_000), walls(&places, false), d);
        for pile in heap.piles.clone() {
            let top = pile.at - vec2(0.0, (pile.chips.len() - 1) as f32 * heap.lift());
            assert!(heap.grab(top, 0.0));
            heap.release(3.0);
            for _ in 0..40 {
                heap.step(1.0 / 60.0);
                if let Some(c) = heap.air.first() {
                    let (mid, _) = count_spot(&heap, c, 0);
                    let words = Rect::from_center_size(mid, vec2(1.1, 0.44) * d);
                    for p in &heap.piles {
                        let high = p.chips.len().saturating_sub(1) as f32 * heap.lift();
                        let on = Rect::from_min_max(p.at - vec2(d * 0.48, high + d * 0.34), p.at + vec2(d * 0.48, d * 0.34));
                        assert!(!words.intersects(on) || mid == heap.shown(c) + vec2(0.0, -0.85 * d), "{mid:?} on {p:?}");
                    }
                }
            }
            for _ in 0..600 {
                heap.step(1.0 / 60.0);
            }
        }
    }

    /// Real presses, a frame at a time at 60 a second: the top chip is flipped
    /// and then hit again and again while it is in the air.
    #[test]
    fn no_chip_of_pokers_stack_crosses_the_rim() {
        for (w, h) in [(960.0, 660.0), (1280.0, 720.0), (1366.0, 768.0), (1240.0, 1000.0), (700.0, 1100.0), (1080.0, 1920.0), (1920.0, 1080.0), (3440.0, 1440.0)] {
            let places = Places::poker(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0)));
            let poker = places.poker.expect("poker's places");
            let felt = ice::long_outline(&places, 0.0, 0.0);
            // From nearly broke to every chip of six players.
            for owns in [20, 500, 1_000, 2_500, 6_000] {
                let case = format!("{w}x{h} with {owns}");
                let mut heap = Heap::default();
                heap.high = 7;
                let most = if poker.tall { 60 } else { 130 };
                heap.lay(&poker_counts(owns, most), walls(&places, false), poker.felt_d);
                assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: laid out");
                let (d, key) = (heap.d, restack_key(&places, heap.walls().parts[0].min));
                for pile in &heap.piles {
                    let top = pile.at.y - (pile.chips.len() - 1) as f32 * heap.lift() - d * 0.34;
                    let covers = Rect::from_min_max(pos2(pile.at.x - d * 0.51, top), pos2(pile.at.x + d * 0.51, pile.at.y + d * 0.46));
                    assert!(!covers.intersects(key), "{case}: {covers:?} on Restack {key:?}");
                }
                if owns >= 1_000 {
                    assert!(heap.piles.len() >= 5, "{case}: only {} piles", heap.piles.len());
                }
                for (round, (x, y)) in [(-4000.0, 4000.0), (300.0, 4000.0), (4000.0, 4000.0)].into_iter().enumerate() {
                    let at = heap.piles[round % heap.piles.len()].at;
                    assert!(heap.grab(at, 0.0), "{case}");
                    heap.drag(pos2(x, y), 1.0);
                    heap.release(2.0);
                    assert_eq!(over_the_rim(&heap, &felt, false), None, "{case}: put down {x} {y}");
                }
            }
        }
    }

    /// Real presses, a frame at a time at 60 a second: the top chip is flipped
    /// and then hit again and again while it is in the air.
    #[test]
    fn clicking_a_flipped_chip_keeps_it_up() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let mut scene = Scene::default();
        let mut time = 100.0;
        let mut frame = |scene: &mut Scene, events: Vec<Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(places.rect),
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                scene.begin(time, true, &[5, 25, 100]);
                ice::table(ui.painter(), &places);
                stack(ui, &places, scene, 600, false);
            });
            out.textures_delta.clear();
        };
        let press = |at: Pos2, pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut scene, vec![]);
        let (at, n) = (scene.heap.piles[0].at, scene.heap.piles[0].chips.len());
        let top = places.at(at - vec2(0.0, (n - 1) as f32 * scene.heap.lift()));
        // No time to hover first: there, down and up.
        frame(&mut scene, vec![Event::PointerMoved(top), press(top, true)]);
        frame(&mut scene, vec![press(top, false)]);
        assert_eq!(scene.heap.air.len(), 1, "the click did not flip it");
        for hit in 0..8 {
            for _ in 0..18 {
                frame(&mut scene, vec![]);
            }
            let c = *scene
                .heap
                .air
                .first()
                .unwrap_or_else(|| panic!("it landed before hit {hit}"));
            let p = places.at(c.at - vec2(8.0, c.h));
            frame(&mut scene, vec![Event::PointerMoved(p), press(p, true)]);
            frame(&mut scene, vec![press(p, false)]);
            assert_eq!(scene.heap.streak, hit + 1, "hit {hit} did nothing");
        }
    }

    /// A hand comes to the left place and goes again: no pile jumps or changes
    /// colour, only those in the way glide, and they all come back.
    #[test]
    fn the_tall_stack_makes_way_without_a_jump() {
        for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let (tall, low) = (column(&places), walls(&places, false));
            let d = chip_size(&places, &tall);
            let mut heap = Heap::default();
            heap.lay(&counts(5_000), tall.clone(), d);
            let was = heap.piles.clone();
            let lying = |heap: &Heap| (0..heap.piles.len()).flat_map(|i| (0..heap.piles[i].chips.len()).map(move |level| (heap.piles[i].chips[level], heap.drawn(i, level)))).collect::<Vec<_>>();
            let drawn = |heap: &Heap| (0..heap.piles.len()).map(|i| (heap.piles[i].chips[0], heap.drawn(i, 0))).collect::<Vec<_>>();
            heap.shift(&counts(4_900), low, chip_size(&places, &walls(&places, false)));
            // As it starts, every pile that stays is drawn where one of its
            // colour was.
            for (colour, at) in drawn(&heap) {
                assert!(was.iter().any(|p| p.chips[0] == colour && p.at.distance(at) < 1.0) || !heap.homing.is_empty(), "{w}x{h}");
            }
            // The bet is paid a frame later: still nothing jumps, on the way
            // there and back.
            let settle = |heap: &mut Heap, mut last: Vec<(usize, Pos2)>| {
                for frame in 0..200 {
                    heap.step(1.0 / 60.0);
                    let now = lying(heap);
                    // Only one that fades in may be where none was.
                    let fresh = |colour: usize| heap.homing.iter().filter(|c| c.fresh && heap.piles[c.pile].chips[c.level] == colour).count();
                    for colour in 0..8 {
                        let of = |all: &[(usize, Pos2)]| all.iter().filter(|c| c.0 == colour).count();
                        let sprung = now.iter().filter(|c| c.0 == colour && !last.iter().any(|l| l.0 == colour && l.1.distance(c.1) < 30.0)).count();
                        assert!(sprung <= fresh(colour), "{w}x{h}: {sprung} chips of {colour} jumped in frame {frame}, {} there, {} before", of(&now), of(&last));
                    }
                    last = now;
                }
            };
            let before = lying(&heap);
            heap.lay(&counts(4_875), walls(&places, false), chip_size(&places, &walls(&places, false)));
            settle(&mut heap, before);
            assert!(heap.homing.is_empty(), "{w}x{h}");
            // And none is left standing where the bets and cards come.
            assert!(heap.piles.iter().all(|p| !heap.walls.in_the_way(p.at, heap.d)), "{w}x{h}: a pile stayed under the bet");
            let before = lying(&heap);
            heap.shift(&counts(4_875), tall.clone(), d);
            settle(&mut heap, before);
            // With the same money it is the same stack again.
            let mut heap = Heap::default();
            heap.lay(&counts(5_000), tall.clone(), d);
            heap.shift(&counts(5_000), walls(&places, false), chip_size(&places, &walls(&places, false)));
            heap.shift(&counts(5_000), tall, d);
            let now: Vec<_> = heap.piles.iter().map(|p| (p.chips[0], p.at)).collect();
            let kept = was.iter().filter(|p| now.contains(&(p.chips[0], p.at))).count();
            assert_eq!(kept, was.len(), "{w}x{h}: {kept} of {}", was.len());
        }
    }

    /// Among friends the stack is still a stack (#131): many piles up the
    /// left, none out in the middle of the felt.
    #[test]
    fn the_friends_stack_is_tall_and_keeps_to_the_left() {
        for (w, h) in [(960.0, 625.0), (1280.0, 765.0), (1366.0, 733.0), (1720.0, 1265.0), (1920.0, 1045.0), (3440.0, 1405.0)] {
            let places = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let room = walls(&places, true);
            let mut heap = Heap::default();
            heap.lay(&counts(4_635), room.clone(), chip_size(&places, &room));
            // (A tall window has less room on the left: one group there.)
            assert!(heap.piles.len() >= if h > w * 0.7 { 5 } else { 10 }, "{w}x{h}: {} piles", heap.piles.len());
            let far = (0..2).map(|i| places.seat(i).buddy.y).fold(f32::MAX, f32::min);
            let up = heap.piles.iter().filter(|p| p.at.y < far).count();
            assert!(up == 0 || up == heap.piles.len(), "{w}x{h}: {up} of {} up beside Restack", heap.piles.len());
            let edge = places.cx - places.pick(300.0, 196.0);
            assert!(heap.piles.iter().all(|p| p.at.x < edge), "{w}x{h}");
        }
    }

    /// A very tall, narrow window: the stack stands up the left, not in a strip
    /// along the bottom (#113).
    #[test]
    fn a_tall_narrow_window_stacks_up_the_left() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(960.0, 1265.0));
        for (places, friends) in [(Places::long(rect), false), (Places::friends(rect), true)] {
            let room = walls(&places, friends);
            let mut heap = Heap::default();
            heap.lay(&counts(4_635), room.clone(), chip_size(&places, &room));
            assert!(heap.piles.len() >= 10, "{friends}: {} piles", heap.piles.len());
            assert!(heap.piles.iter().all(|p| p.at.x < places.cx - places.rx * 0.4), "{friends}: {:?}", heap.piles.iter().map(|p| p.at).collect::<Vec<_>>());
        }
    }
}

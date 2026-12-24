//! What is pressed: the three chips with the picked one ringed, Undo, Clear,
//! ×2 and Max, the coral button and the moves.

use banada_ui as kit;
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Align2, Color32, CursorIcon, Id, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2};

use super::{
    chips,
    draw::{self, ink, rgb, rgba, Xf},
    keys,
    labels::{mono, sans},
    motion,
    places::{Move, Places},
    Scene,
};
use crate::{
    services::card_sounds::{self, Cue},
    shell::games::tabletop as top,
};

/// The rack's lift: quick, and a little past where it stops.
const LIFT: [f32; 4] = [0.3, 1.6, 0.5, 1.0];
/// The ring round what has the keyboard.
pub(super) const FOCUS: Color32 = Color32::from_rgb(0xc4, 0xf8, 0xff);

/// Something to press at `rect` (points), with its accessible name.
pub(super) fn press(ui: &egui::Ui, id: Id, rect: Rect, name: &str, enabled: bool) -> Response {
    let enabled = enabled && ui.is_enabled();
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

fn id(of: impl std::hash::Hash + std::fmt::Debug) -> Id {
    motion::key("press", of)
}

/// A chip of the rack as it is written and named.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct RackChip<'a> {
    pub label: &'a str,
    /// "60M chip"; ", picked" is added to the picked one's.
    pub name: &'a str,
}

/// The chips of the rack. Returns the one clicked.
pub(in crate::shell::games) fn rack(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, chips_shown: &[RackChip], picked: usize, enabled: bool) -> Option<usize> {
    let mut clicked = None;
    scene.faces = chips_shown.iter().map(|c| c.label.to_owned()).collect();
    for (i, chip) in chips_shown.iter().enumerate() {
        let d = places.len(places.rack_d);
        let centre = places.at(places.rack_chip(i));
        let on = i == picked;
        let name = if on { format!("{}, picked", chip.name) } else { chip.name.to_owned() };
        let round = Rect::from_center_size(centre, Vec2::splat(d));
        let response = press(ui, id(("chip", i)), round, &name, enabled);
        // Only the chip itself is it, not its square's corners.
        let near = |p: Option<Pos2>| p.is_none_or(|p| p.distance(centre) <= d / 2.0 + 1.0);
        let over = enabled && response.hovered() && near(response.hover_pos());
        let down = over && response.is_pointer_button_down_on();
        // The picked chip stands out of the rack; the small table's less.
        let (lift, scale) = if on && places.small { (-2.0, 1.04) } else if down { (2.0, 0.95) } else if on { (-10.0, 1.06) } else if over { (-6.0, 1.0) } else { (0.0, 1.0) };
        let at = scene.motion.glide(motion::key("rack", i), pos2(lift, scale), 0.16, LIFT);
        let mut shapes = chips::face(ui.painter(), scene.look.chips, centre, d, i, chip.label);
        if on {
            let (out, wide) = places.pick((4.0, 3.0), (2.25, 2.0));
            // Its glow, under the ring.
            for (more, soft) in places.pick([(6.0, 0.10), (4.0, 0.18), (2.0, 0.28)], [(2.5, 0.10), (1.75, 0.18), (1.0, 0.28)]) {
                let r = d / 2.0 + places.len(out + more);
                shapes.push(draw::closed(draw::ellipse(centre, r, r), places.len(wide + 2.0), ink::WARM.gamma_multiply(soft)));
            }
            shapes.push(draw::closed(draw::ellipse(centre, d / 2.0 + places.len(out), d / 2.0 + places.len(out)), places.len(wide), ink::WARM));
        }
        if response.has_focus() {
            shapes.push(draw::closed(draw::ellipse(centre, d / 2.0 + places.len(4.0), d / 2.0 + places.len(4.0)), places.len(2.0), FOCUS));
        }
        let alpha = if enabled { 1.0 } else { 0.3 };
        draw::paint(ui.painter(), shapes, Xf { scale: Vec2::splat(at.y), shift: vec2(0.0, places.len(at.x)), alpha, ..Xf::about(centre) });
        if response.clicked() && enabled && near(response.interact_pointer_pos()) {
            clicked = Some(i);
            // Picked up. A click on the picked chip puts it down, which is
            // heard where it lands.
            if !on {
                card_sounds::play(Cue::Bet, ui.input(|i| i.time));
            }
        }
    }
    clicked
}

/// A plain button in `rect` (units): Undo, Rules, ... A key like the moves',
/// with no light round it.
pub(in crate::shell::games) fn out_button(ui: &mut egui::Ui, places: &Places, rect: Rect, face: &str, name: &str, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("out", name)), area, name, enabled);
    let hot = enabled && response.hovered();
    let color = if hot { ink::CYAN } else { rgb(0x5a6cb4) };
    let key = keys::Key { rect: area, round: places.len(10.0), depth: places.len(places.pick(4.0, 3.0)), edge: places.len(1.5), color, lit: keys::Lit::None, enabled };
    let face_at = key.paint(ui, places, &response, id(("out-lit", name)));
    let painter = ui.painter();
    let alpha = if enabled { 1.0 } else { 0.38 };
    let style = mono(places, places.pick(13.0, 11.5), 0.08, true);
    let words = if hot { ink::CYAN } else { ink::TEXT };
    top::words(painter, face_at.center(), Align2::CENTER_CENTER, area.width() - 4.0, face, &style, words.gamma_multiply(alpha));
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), places.len(10.0), Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

/// What the Undo, Clear, ×2 and Max buttons may do, and how ×2 and Max are
/// named ("Double your bet", "The most: 2.4B").
pub(in crate::shell::games) struct RackButtons<'a> {
    pub enabled: [bool; 4],
    pub double_name: &'a str,
    pub max_name: &'a str,
}

/// Returns the one clicked: 0 Undo, 1 Clear, 2 ×2, 3 Max.
pub(in crate::shell::games) fn rack_buttons(ui: &mut egui::Ui, places: &Places, look: &RackButtons) -> Option<usize> {
    let faces = [("Undo", "Undo"), ("Clear", "Clear"), ("×2", look.double_name), ("Max", look.max_name)];
    let mut clicked = None;
    for (i, (rect, (face, name))) in places.rack_buttons().into_iter().zip(faces).enumerate() {
        if out_button(ui, places, rect, face, name, look.enabled[i]) {
            clicked = Some(i);
        }
    }
    clicked
}

/// A few words under ×2 and Max: why they are greyed.
pub(in crate::shell::games) fn greyed_why(ui: &egui::Ui, places: &Places, words: &str) {
    let max = places.rack_buttons()[3];
    let at = places.at(pos2(max.center().x, max.bottom() + places.pick(13.0, 10.0)));
    let style = sans(places, places.pick(13.0, 11.5));
    let area = top::words(ui.painter(), at, Align2::CENTER_CENTER, places.len(max.width() + 24.0), words, &style, ink::WARM);
    top::named(ui, area, words);
}

/// A soft light round a box, as `box-shadow: 0 0 blur color`.
fn light(places: &Places, area: Rect, round: f32, blur: f32, color: Color32) -> Shape {
    Shadow { offset: [0, 0], blur: places.len(blur).min(255.0) as u8, spread: 0, color }.as_shape(area, round).into()
}

/// A button's two lines, one over the other in its middle. `air`: units the
/// name keeps free on each side.
#[allow(clippy::too_many_arguments)]
fn two_lines(painter: &egui::Painter, places: &Places, area: Rect, air: f32, (name, size, spacing): (&str, f32, f32), (under, under_size): (&str, f32), gap: f32, color: Color32, under_color: Color32) {
    let tall = size + gap + under_size;
    let top_y = area.center().y - places.len(tall) / 2.0;
    let style = mono(places, size, spacing, true);
    let room = area.width() - places.len(2.0 * air);
    top::words(painter, pos2(area.center().x, top_y + places.len(size) / 2.0), Align2::CENTER_CENTER, room, name, &style, color);
    let under_at = pos2(area.center().x, top_y + places.len(size + gap + under_size / 2.0));
    top::words(painter, under_at, Align2::CENTER_CENTER, area.width() - places.len(12.0), under, &sans(places, under_size), under_color);
}

/// What the coral button's large words keep free on each side, in units.
const CORAL_AIR: f32 = 18.0;

/// The one call to action, filled coral ("Deal 360M + 480M" over a line).
/// Its accessible name is `words`.
pub(in crate::shell::games) fn coral(ui: &mut egui::Ui, places: &Places, words: &str, under: &str, enabled: bool) -> bool {
    coral_at(ui, places, places.coral(), words, under, enabled)
}

/// The same in `rect` (units), where a page's call is wider.
pub(in crate::shell::games) fn coral_at(ui: &mut egui::Ui, places: &Places, rect: Rect, words: &str, under: &str, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = press(ui, id("coral"), area, words, enabled);
    let (k, shown) = weighed(ui, &response, area, enabled);
    let painter = ui.painter();
    let round = places.len(16.0);
    let (size, under_size) = places.pick((27.0, 14.5), (20.0, 12.5));
    if enabled {
        painter.add(light(places, shown, round, 26.0, rgba(0xff6a_5c80)));
        // Under the pointer: a little brighter.
        let fill = if response.hovered() { Color32::from_rgb(0xff, 0x94, 0x83) } else { ink::CORAL };
        painter.rect_filled(shown, round, fill);
        coral_words(painter, places, shown, (words, size * k), (under, under_size * k), ink::GROUND);
    } else {
        painter.rect_stroke(shown, round, Stroke::new(places.len(1.0), ink::LINE), StrokeKind::Inside);
        coral_words(painter, places, shown, (words, size), (under, under_size), ink::MUTED);
    }
    if response.has_focus() {
        painter.rect_stroke(shown.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

/// The coral button's words: in its middle alone, or over a line that says
/// why it can't be pressed.
fn coral_words(painter: &egui::Painter, places: &Places, area: Rect, (name, size): (&str, f32), under: (&str, f32), color: Color32) {
    if under.0.is_empty() {
        let style = mono(places, size, 0.08, true);
        top::words(painter, area.center(), Align2::CENTER_CENTER, area.width() - places.len(2.0 * CORAL_AIR), name, &style, color);
    } else {
        two_lines(painter, places, area, CORAL_AIR, (name, size, 0.08), under, 5.0, color, color);
    }
}

/// A table button under the finger: how much smaller or larger it is, and
/// where it is drawn.
fn weighed(ui: &egui::Ui, response: &egui::Response, area: Rect, enabled: bool) -> (f32, Rect) {
    let p = if enabled { kit::feel::press(ui, response) } else { 0.0 };
    let k = 1.0 - 0.035 * p;
    (k, Rect::from_center_size(area.center() + vec2(0.0, 2.0 * p), area.size() * k))
}

/// A move of the hand in `rect` (units, from `Places::moves`): its name, which
/// is its accessible name too, and a line. Double, Split and Surrender light
/// up as they come.
pub(in crate::shell::games) fn move_button(ui: &mut egui::Ui, places: &Places, rect: Rect, which: Move, name: &str, under: &str, enabled: bool) -> bool {
    let lit = if which.big() { keys::Lit::None } else { keys::Lit::Comes };
    framed(ui, places, rect, move_color(which), which.big(), lit, name, under, enabled)
}

/// An answer to the insurance or even money question, in the colour of
/// `like`. `offer`: it is the thing on offer, and lights up.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell::games) fn answer_button(ui: &mut egui::Ui, places: &Places, rect: Rect, like: Move, name: &str, under: &str, enabled: bool, offer: bool) -> bool {
    let (color, lit) = if offer { (ink::WARM, keys::Lit::Comes) } else { (move_color(like), keys::Lit::None) };
    framed(ui, places, rect, color, false, lit, name, under, enabled)
}

/// Hit and Stand while a question waits: in their places, not to be pressed.
pub(in crate::shell::games) fn resting_keys(ui: &mut egui::Ui, places: &Places) {
    let [hit, stand] = [Move::Hit, Move::Stand].map(|m| (m, places.moves(&[m])[0]));
    move_button(ui, places, hit.1, hit.0, "Hit", "take a card", false);
    move_button(ui, places, stand.1, stand.0, "Stand", "stay", false);
}

/// A way out of the table that isn't a move: a key with no light.
pub(in crate::shell::games) fn door_button(ui: &mut egui::Ui, places: &Places, rect: Rect, name: &str, under: &str, enabled: bool) -> bool {
    framed(ui, places, rect, ink::CYAN, false, keys::Lit::None, name, under, enabled)
}

/// A move's colour: its button's, and its name's on the "By the book" line.
pub(super) fn move_color(which: Move) -> Color32 {
    match which {
        Move::Double => ink::AMBER,
        Move::Hit => ink::MINT,
        Move::Stand => ink::CORAL,
        Move::Split => ink::VIOLET,
        Move::Surrender => ink::CYAN,
    }
}

#[allow(clippy::too_many_arguments)]
fn framed(ui: &mut egui::Ui, places: &Places, rect: Rect, color: Color32, big: bool, lit: keys::Lit, name: &str, under: &str, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("move", name)), area, name, enabled);
    let round = places.len(if big { 14.0 } else { 11.0 });
    let depth = places.len(if big { places.pick(6.0, 5.0) } else { places.pick(5.0, 4.0) });
    let key = keys::Key { rect: area, round, depth, edge: places.len(2.5).max(1.5), color, lit, enabled };
    let shown = key.paint(ui, places, &response, id(("move-lit", name)));
    let painter = ui.painter();
    let alpha = if enabled { 1.0 } else { 0.38 };
    let size = if big { places.pick(24.0, 20.0) } else { places.pick(15.0, 13.0) };
    let under_size = if places.small { 12.0 } else if big { 14.0 } else { 13.0 };
    let gap = places.pick(if big { 6.0 } else { 3.0 }, 2.0);
    two_lines(painter, places, shown, 6.0, (name, size, 0.08), (under, under_size), gap, color.gamma_multiply(alpha), ink::TEXT.gamma_multiply(alpha));
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

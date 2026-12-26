//! What is pressed: the chips with the picked one lifted and glowing, the
//! small keys Undo, Clear, ×2 and Max, the coral button, the moves, "Ask Mr.
//! Walrus" and the tip.

use banada_ui as kit;
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Align2, Color32, CursorIcon, Id, Key as Letter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2};

use super::{
    chips,
    draw::{self, ink, rgb, rgba, Xf},
    keys,
    labels::{mono, sans},
    lock,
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

/// Set while something lies over the table (the Rules): no key presses it.
pub(in crate::shell::games) fn keys_off(ctx: &egui::Context, off: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("full-table-keys-off"), off));
}

/// Was `key` just typed, for the table? Taken if so.
pub(in crate::shell::games) fn typed(ui: &egui::Ui, key: Letter) -> bool {
    // Space on a button the keyboard is on presses that button.
    if !listening(ui) || key == Letter::Space && ui.memory(|m| m.focused().is_some()) {
        return false;
    }
    ui.input_mut(|i| {
        let found = i.events.iter().position(|e| {
            matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers, .. } if *k == key && !modifiers.ctrl && !modifiers.command && !modifiers.alt)
        });
        found.map(|at| i.events.remove(at)).is_some()
    })
}

/// Are the keys the table's just now? Not while something lies over it, nor
/// while something is being typed.
fn listening(ui: &egui::Ui) -> bool {
    let off = ui.ctx().data(|d| d.get_temp::<bool>(Id::unique("full-table-keys-off"))).unwrap_or(false);
    // Nor under the player card.
    !off && crate::shell::buddy::lineup::asked_card(ui.ctx()).is_none() && ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input()
}

/// The side bet a held key stands for, by the arcs' places from left to right:
/// Shift, Ctrl and Alt. `None` with none of them, or more than one (AltGr is
/// Ctrl and Alt).
fn side_of(m: egui::Modifiers) -> Option<usize> {
    let held = [m.shift, m.ctrl || m.command, m.alt];
    let mut on = held.iter().enumerate().filter(|h| *h.1).map(|h| h.0);
    on.next().filter(|_| on.next().is_none())
}

/// The side bet lit because its key is held down.
pub(in crate::shell::games) fn held_side(ui: &egui::Ui) -> Option<usize> {
    listening(ui).then(|| side_of(ui.input(|i| i.modifiers))).flatten()
}

/// A number key just typed: which chip, and the side bet held with it. The key
/// is known by its place on the keyboard: Shift+1 types "!", and layouts differ.
fn number_typed(ui: &egui::Ui, n: Letter) -> Option<Option<usize>> {
    if !listening(ui) {
        return None;
    }
    ui.input_mut(|i| {
        let found = i.events.iter().enumerate().find_map(|(at, e)| match e {
            egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers } if physical_key.unwrap_or(*key) == n => {
                let held = [modifiers.shift, modifiers.ctrl || modifiers.command, modifiers.alt];
                let side = side_of(*modifiers);
                (side.is_some() || !held.contains(&true)).then_some((at, side))
            }
            _ => None,
        });
        found.map(|(at, side)| {
            i.events.remove(at);
            side
        })
    })
}

/// How long Space rests before it may stand, and how long Stand has been there.
const SPACE_QUIET: f64 = 0.5;
const STAND_SETTLES: f64 = 0.3;

#[derive(Clone, Copy)]
struct Spaced {
    last: f64,
    /// This frame's press came after enough quiet.
    fresh: bool,
}

/// Note every press of Space, before anything takes it: call once a frame,
/// ahead of the table. A burst of presses must never stand on a new hand.
pub(in crate::shell::games) fn watch_space(ui: &egui::Ui) {
    let (now, pressed) = ui.input(|i| {
        let pressed = i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Letter::Space, pressed: true, .. }));
        (i.time, pressed)
    });
    let id = Id::unique("full-table-space");
    let last = ui.data(|d| d.get_temp::<Spaced>(id)).map_or(f64::NEG_INFINITY, |s| s.last);
    let kept = if pressed { Spaced { last: now, fresh: now - last >= SPACE_QUIET } } else { Spaced { last, fresh: false } };
    ui.data_mut(|d| d.insert_temp(id, kept));
}

/// Space as Stand's second key. `ready`: the cards have landed and Stand can
/// be pressed.
fn space_stands(ui: &egui::Ui, ready: bool) -> bool {
    space_settled(ui, Id::unique("full-table-stand"), ready)
}

/// Space, once what it presses (`id`) has been ready for a moment.
fn space_settled(ui: &egui::Ui, id: Id, ready: bool) -> bool {
    let (now, frame) = (ui.input(|i| i.time), ui.ctx().cumulative_frame_nr());
    // (since, the last frame it was ready)
    let seen = ui.data(|d| d.get_temp::<(f64, u64)>(id)).filter(|s| frame <= s.1 + 1);
    if !ready {
        ui.data_mut(|d| d.remove::<(f64, u64)>(id));
        return false;
    }
    let since = seen.map_or(now, |s| s.0);
    ui.data_mut(|d| d.insert_temp(id, (since, frame)));
    let fresh = ui.data(|d| d.get_temp::<Spaced>(Id::unique("full-table-space"))).is_some_and(|s| s.fresh);
    fresh && now - since >= STAND_SETTLES && typed(ui, Letter::Space)
}

/// Space as No thanks' second key, with Stand's guard: a burst of presses
/// that dealt the hand never answers the question.
pub(in crate::shell::games) fn space_declines(ui: &egui::Ui, ready: bool) -> bool {
    // Its own clock: the resting Stand under the question keeps Stand's.
    space_settled(ui, Id::unique("full-table-declines"), ready)
}

/// Was Space just typed, for the table? Taken if so.
pub(in crate::shell::games) fn space_typed(ui: &egui::Ui) -> bool {
    typed(ui, Letter::Space)
}

/// R: the last bet again. Pressed while a hand is still on the table it is
/// kept, not lost, and runs once the table is clear.
pub(in crate::shell::games) fn repeat_typed(ui: &egui::Ui) -> bool {
    typed(ui, letter::REPEAT)
}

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
    /// How much of its price is left to bet: under 1 it can't be afforded.
    pub near: f32,
}

/// How much of a chip worth `price` the `left` chips are.
pub(in crate::shell::games) fn near(left: u64, price: u32) -> f32 {
    (left as f64 / f64::from(price.max(1))) as f32
}

/// What was done with the rack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Racked {
    /// A chip clicked, or its number typed: it is picked up.
    Pick(usize),
    /// Its number typed again: it goes on the bet.
    Again(usize),
    /// Its number with a side bet's key held: it goes there, and the picked
    /// chip stays the one it was.
    Side(usize, usize),
}

/// The number keys of the rack's chips.
const NUMBERS: [Letter; 5] = [Letter::Num1, Letter::Num2, Letter::Num3, Letter::Num4, Letter::Num5];

/// How big `words`' little box is.
fn kbd_size(painter: &egui::Painter, places: &Places, words: &str) -> Vec2 {
    let font = kit::mono_bold(places.label(places.pick(10.0, 8.5)));
    let said = painter.layout_no_wrap(words.to_uppercase(), font, Color32::WHITE).size();
    let side = places.len(places.pick(15.0, 12.0)).max(said.y);
    vec2(side.max(said.x + places.len(6.0)), side)
}

/// Where `rect`'s key and the letters on its corners are, for an outline that
/// runs round them all, as wide on both sides. `spaced`: Space is on its right
/// corner.
pub(in crate::shell::games) fn with_letters(ui: &egui::Ui, places: &Places, rect: Rect, spaced: bool) -> Rect {
    let area = places.area(rect);
    let one = kbd_size(ui.painter(), places, "S") / 2.0;
    let side = if spaced { kbd_size(ui.painter(), places, "Space").x / 2.0 } else { one.x };
    // The key's own foot; more would lie on the felt's edge.
    let foot = places.len(4.0);
    Rect::from_min_max(area.min - vec2(side, one.y), area.max + vec2(side, foot))
}

/// Chip `i` of the rack with its number's badge under it: what a mark round
/// the chip has to go round, with the same room above and below.
pub(in crate::shell::games) fn chip_with_number(ui: &egui::Ui, places: &Places, i: usize) -> Rect {
    let d = places.len(places.rack_d);
    let centre = places.at(places.rack_chip(i));
    let badge = centre.y + d / 2.0 + places.len(places.pick(5.5, 3.0)) + kbd_size(ui.painter(), places, "1").y / 2.0;
    Rect::from_min_max(pos2(centre.x - d / 2.0, centre.y - d / 2.0), pos2(centre.x + d / 2.0, badge))
}

/// A key's letter in its little box, its middle at `c`.
pub(super) fn kbd(painter: &egui::Painter, places: &Places, c: Pos2, words: &str, color: Color32, fill: Color32) {
    let size = places.label(places.pick(10.0, 8.5));
    let galley = painter.layout_no_wrap(words.to_uppercase(), kit::mono_bold(size), color);
    let area = Rect::from_center_size(c, kbd_size(painter, places, words));
    painter.rect(area, places.len(4.0), fill, Stroke::new(1.0, color.gamma_multiply(0.75)), StrokeKind::Inside);
    painter.galley(c - galley.size() / 2.0, galley, color);
}

/// A key's badge on the top left corner of the key at `area` (on screen), half
/// outside it. A hotkey is never written in a key's words, which stay in its
/// middle.
pub(in crate::shell::games) fn badge(painter: &egui::Painter, places: &Places, area: Rect, words: &str, color: Color32, fill: Color32) {
    let inset = corner_inset(places);
    kbd(painter, places, area.min + vec2(inset, inset), words, color, fill);
}

/// The chips of the rack, and what was done with one by the pointer or by its
/// number. `picked`: the one lifted (none: any number past the last).
/// One that can't be afforded only shakes.
pub(in crate::shell::games) fn rack(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, chips_shown: &[RackChip], picked: usize, enabled: bool) -> Option<Racked> {
    let mut clicked = None;
    scene.faces = chips_shown.iter().map(|c| c.label.to_owned()).collect();
    for (i, chip) in chips_shown.iter().enumerate() {
        let d = places.len(places.rack_d);
        let centre = places.at(places.rack_chip(i));
        let shut = chip.near < 1.0;
        let free = scene.locks.step(i, chip.near, scene.now, scene.moves);
        let on = i == picked && !shut;
        let name = if shut { format!("{}, not enough left", chip.name) } else if on { format!("{}, picked", chip.name) } else { chip.name.to_owned() };
        let round = Rect::from_center_size(centre, Vec2::splat(d));
        let response = press(ui, id(("chip", i)), round, &name, enabled);
        // Only the chip itself is it, not its square's corners.
        let near = |p: Option<Pos2>| p.is_none_or(|p| p.distance(centre) <= d / 2.0 + 1.0);
        let over = enabled && response.hovered() && near(response.hover_pos());
        if over {
            ui.ctx().set_cursor_icon(if shut { CursorIcon::NotAllowed } else { CursorIcon::Grab });
        }
        let shows = over || response.has_focus();
        let peek = scene.motion.glide(motion::key("peek", i), pos2(if shows { 1.0 } else { 0.0 }, 0.0), 0.18, draw::EASE).x;
        let down = over && response.is_pointer_button_down_on();
        // The picked chip stands out of the rack; the small table's less.
        let (lift, scale) = match () {
            _ if free < 1.0 => (0.0, 1.0),
            _ if on => places.pick((-12.0, 1.18), (-6.0, 1.14)),
            _ if down => (-2.0, 0.95),
            _ if over => (-6.0, 1.0),
            _ => (0.0, 1.0),
        };
        let at = scene.motion.glide(motion::key("rack", i), pos2(lift, scale), 0.16, LIFT);
        let mut shapes = Vec::new();
        if on && free >= 1.0 {
            // A dark drop under it, then a glow of its own colour.
            let drop = centre + vec2(0.0, places.len(10.0));
            shapes.push(Shape::from(Shadow { offset: [0, 0], blur: places.len(8.0).min(255.0) as u8, spread: 0, color: Color32::from_black_alpha(160) }.as_shape(Rect::from_center_size(drop, Vec2::splat(d * 0.86)), d)));
            for (blur, strong) in [(16.0, 0.75), (7.0, 0.9)] {
                let glow = Shadow { offset: [0, 0], blur: places.len(blur).min(255.0) as u8, spread: 0, color: chips::color(i).gamma_multiply(strong) };
                shapes.push(Shape::from(glow.as_shape(Rect::from_center_size(centre, Vec2::splat(d * 0.94)), d)));
            }
        }
        let shaken = scene.motion.shake(motion::key("locked", i));
        let alpha = if enabled { 1.0 } else { 0.3 };
        if free < 1.0 {
            scene.motion.busy_until(if free > 0.0 || !shut { scene.now + 0.1 } else { 0.0 });
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(alpha);
            let c = centre + vec2(places.len(shaken), 0.0);
            lock::Shut { set: scene.look.chips, chip: i, words: chip.label, c, d, near: chip.near, free, peek, timed: scene.timed }.paint(&painter);
        } else {
            shapes.extend(chips::face(ui.painter(), scene.look.chips, centre, d, i, chip.label));
        }
        if response.has_focus() {
            shapes.push(draw::closed(draw::ellipse(centre, d / 2.0 + places.len(4.0), d / 2.0 + places.len(4.0)), places.len(2.0), FOCUS));
        }
        draw::paint(ui.painter(), shapes, Xf { scale: Vec2::splat(at.y), shift: vec2(0.0, places.len(at.x)), alpha, ..Xf::about(centre) });
        if enabled {
            kbd(ui.painter(), places, centre + vec2(0.0, d / 2.0 + places.len(places.pick(5.5, 3.0))), &(i + 1).to_string(), if shut { ink::BODY.gamma_multiply(0.4) } else { ink::BODY }, ink::GROUND);
        }
        let key = NUMBERS.get(i).and_then(|&n| enabled.then(|| number_typed(ui, n)).flatten());
        if key.is_some() || response.clicked() && enabled && near(response.interact_pointer_pos()) {
            if shut {
                scene.motion.nudge(motion::key("locked", i));
                continue;
            }
            clicked = Some(match key {
                Some(Some(side)) => Racked::Side(i, side),
                Some(None) if on => Racked::Again(i),
                _ => Racked::Pick(i),
            });
            // Picked up. A click on the picked chip puts it down, which is
            // heard where it lands.
            if matches!(clicked, Some(Racked::Pick(_))) && !on {
                card_sounds::play(Cue::Bet, ui.input(|i| i.time));
            }
        }
    }
    clicked
}

/// How far a quiet key's edge hangs under its place (units).
pub(in crate::shell::games) const KEY_EDGE: f32 = 5.0;

/// A quiet key in `rect` (units): a key like the moves' with no light round it
/// and, when greyed, why under its name.
fn quiet_key(ui: &mut egui::Ui, places: &Places, rect: Rect, face: &str, why: &str, name: &str, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = kit::cursor::over_key(press(ui, id(("out", name)), area, name, enabled), enabled);
    let round = places.len(places.pick(13.0, 11.0));
    let dead = Some(rgb(0x333b63));
    let key = keys::Key { rect: area, round, depth: places.len(KEY_EDGE), edge: places.len(2.0).max(1.0), color: rgb(0x8b97c6), lit: keys::Lit::None, enabled, dead, fill: cap() };
    let shown = key.paint(ui, places.s, &response, id(("out-lit", name)));
    let painter = ui.painter();
    let color = if enabled { rgb(0x8b97c6) } else { rgb(0x69739e) };
    let style = mono(places, places.pick(13.0, 12.5), 0.07, true);
    if why.is_empty() {
        top::words(painter, shown.center(), Align2::CENTER_CENTER, area.width() - 6.0, face, &style, color);
    } else {
        let (size, under) = places.pick((13.0, 11.0), (12.0, 10.5));
        two_lines(painter, places, shown, 4.0, (face, size, 0.07), (why, under), 3.0, color, color);
    }
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

/// A thin key beside the table with its letter in it: "Hands", "Skip ahead".
/// `on`: what it opens is open. Its letter presses it.
pub(in crate::shell::games) fn quiet_box(ui: &mut egui::Ui, places: &Places, rect: Rect, words: &str, (key, letter): (Letter, &str), name: &str, on: bool) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("box", name)), area, name, true);
    let typed = typed(ui, key);
    let painter = ui.painter();
    let round = places.len(places.pick(12.0, 10.0));
    let edge = if on || response.hovered() { ink::CYAN } else { ink::LINE };
    let color = if on || response.hovered() { ink::CYAN } else { ink::TEXT };
    painter.rect(area, round, rgb(0x0a1130), Stroke::new(places.len(1.0).max(1.0), edge), StrokeKind::Inside);
    let style = mono(places, places.pick(13.0, 11.5), 0.08, true);
    top::words(painter, area.center(), Align2::CENTER_CENTER, area.width() - places.len(12.0), words, &style, color);
    badge(painter, places, area, letter, color, ink::GROUND);
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() || typed
}

/// A plain quiet key: Rules-like things beside the table's own.
pub(in crate::shell::games) fn out_button(ui: &mut egui::Ui, places: &Places, rect: Rect, face: &str, name: &str, enabled: bool) -> bool {
    quiet_key(ui, places, rect, face, "", name, enabled)
}

/// What the Undo, Clear, ×2 and Max buttons may do, how ×2 and Max are named
/// ("Double your bet", "The most: 2.4B") and why they are greyed (empty: said
/// nowhere).
pub(in crate::shell::games) struct RackButtons<'a> {
    pub enabled: [bool; 4],
    pub double_name: &'a str,
    pub max_name: &'a str,
    pub whys: [&'a str; 2],
}

/// Returns the one clicked: 0 Undo, 1 Clear, 2 ×2, 3 Max.
pub(in crate::shell::games) fn rack_buttons(ui: &mut egui::Ui, places: &Places, look: &RackButtons) -> Option<usize> {
    let faces = [("Undo", "Undo", ""), ("Clear", "Clear", ""), ("×2", look.double_name, look.whys[0]), ("Max", look.max_name, look.whys[1])];
    let mut clicked = None;
    for (i, (rect, (face, name, why))) in places.rack_buttons().into_iter().zip(faces).enumerate() {
        let why = if look.enabled[i] { "" } else { why };
        let (key, cap) = letter::RACK[i];
        let typed = look.enabled[i] && typed(ui, key);
        if quiet_key(ui, places, rect, face, why, name, look.enabled[i]) || typed {
            clicked = Some(i);
        }
        // No room beside the word: the letter sits on the corner, greyed
        // with its key.
        let color = if look.enabled[i] { rgb(0x8b97c6) } else { rgb(0x69739e) };
        badge(ui.painter(), places, places.area(rect), cap, color, ink::GROUND);
    }
    clicked
}

/// The dark of a key's cap, at rest and under the pointer.
fn cap() -> [Color32; 2] {
    [rgb(0x0a1130), rgb(0x142150)]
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
    top::words(painter, under_at, Align2::CENTER_CENTER, area.width() - places.len(air), under, &sans(places, under_size), under_color);
}

/// What the coral button's large words keep free on each side, in units.
const CORAL_AIR: f32 = 12.0;

/// The one call to action, a filled coral key ("Deal 360M", or with a line
/// under it that says why it can't be pressed). Its accessible name is `words`.
pub(in crate::shell::games) fn coral(ui: &mut egui::Ui, places: &Places, words: &str, under: &str, enabled: bool) -> bool {
    coral_at(ui, places, places.coral(), words, under, enabled)
}

/// The same in `rect` (units), where a page's call is wider.
pub(in crate::shell::games) fn coral_at(ui: &mut egui::Ui, places: &Places, rect: Rect, words: &str, under: &str, enabled: bool) -> bool {
    filled(ui, places, rect, words, under, "", false, enabled)
}

/// Deal or Repeat, which Space presses too. `quiet`: a chip is in hand, and it
/// doesn't glow.
pub(in crate::shell::games) fn go(ui: &mut egui::Ui, places: &Places, words: &str, under: &str, quiet: bool, enabled: bool) -> bool {
    let pressed = enabled && (typed(ui, Letter::Space) || words == "Repeat" && typed(ui, letter::REPEAT));
    // Repeat shows its own letter (Space presses it too).
    let letter = if words == "Repeat" { "R" } else { "Space" };
    filled(ui, places, places.coral(), words, under, letter, quiet, enabled) || pressed
}

/// The lesson's "Next": the coral button in a place of its own, with no letter.
/// Space and Enter press it too, but where the keyboard is on something else.
pub(in crate::shell::games) fn next(ui: &mut egui::Ui, places: &Places, rect: Rect, words: &str) -> bool {
    let on_it = ui.memory(|m| m.focused().is_none());
    let typed = on_it && [Letter::Space, Letter::Enter].map(|k| typed(ui, k)).contains(&true);
    filled(ui, places, rect, words, "", "", false, true) || typed
}

#[allow(clippy::too_many_arguments)]
fn filled(ui: &mut egui::Ui, places: &Places, rect: Rect, words: &str, under: &str, letter: &str, quiet: bool, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = kit::cursor::over_key(press(ui, id("coral"), area, words, enabled), enabled);
    let p = if enabled { kit::feel::press(ui, &response).clamp(-0.3, 1.0) } else { 0.0 };
    let depth = places.len(6.0);
    let shown = area.translate(vec2(0.0, depth * p));
    let painter = ui.painter();
    let round = places.len(15.0);
    if enabled && !quiet {
        painter.add(light(places, shown, round, 26.0, rgba(0xff6a_5c80)));
    }
    let (fill, ink_of, edge) = match () {
        _ if !enabled => (rgb(0xa55f58), rgb(0x2a1116), rgb(0x6d3434)),
        _ if response.hovered() => (Color32::from_rgb(0xff, 0x94, 0x83), ink::GROUND, rgb(0xa94d4d)),
        _ => (ink::CORAL, ink::GROUND, rgb(0xa94d4d)),
    };
    painter.rect_filled(Rect::from_min_max(shown.min, pos2(area.right(), area.bottom() + depth)), round, edge);
    painter.rect_filled(shown, round, fill);
    let size = places.pick(22.0, 17.0);
    if under.is_empty() {
        let style = mono(places, size, 0.08, true);
        let room = shown.width() - places.len(2.0 * CORAL_AIR);
        top::words(painter, shown.center(), Align2::CENTER_CENTER, room, words, &style, ink_of);
        if !letter.is_empty() {
            badge(painter, places, shown, letter, fill, ink::GROUND);
        }
    } else {
        two_lines(painter, places, shown, CORAL_AIR, (words, places.pick(19.0, 15.0), 0.08), (under, places.pick(12.5, 11.0)), 4.0, ink_of, ink_of);
    }
    if response.has_focus() {
        painter.rect_stroke(shown.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

/// Every key of the card tables, in one place (besides 1 to 5 for the chips
/// and Space for Deal, and for Stand after a rest): the key and what is
/// written on it.
pub(in crate::shell::games) mod letter {
    use eframe::egui::Key;
    pub const HIT: (Key, &str) = (Key::W, "W");
    pub const STAND: (Key, &str) = (Key::S, "S");
    pub const DOUBLE: (Key, &str) = (Key::D, "D");
    pub const SPLIT: (Key, &str) = (Key::A, "A");
    pub const SURRENDER: (Key, &str) = (Key::X, "X");
    pub const INSURE: (Key, &str) = (Key::E, "E");
    /// Never Space: spammed between hands, it must not answer him.
    pub const NO_THANKS: (Key, &str) = (Key::S, "S");
    pub const ASK: (Key, &str) = (Key::E, "E");
    /// Undo, Clear, ×2 and Max, in the order they are drawn.
    pub const RACK: [(Key, &str); 4] = [(Key::Z, "Z"), (Key::C, "C"), (Key::X, "X"), (Key::F, "F")];
    pub const REPEAT: Key = Key::R;
    /// Poker's.
    pub const FOLD: (Key, &str) = (Key::S, "S");
    pub const CALL: (Key, &str) = (Key::W, "W");
    pub const RAISE: (Key, &str) = (Key::D, "D");
    pub const HANDS: (Key, &str) = (Key::H, "H");
    pub const SHOW: (Key, &str) = (Key::V, "V");
    pub const SKIP: (Key, &str) = (Key::Space, "Space");
    /// Undo, Clear, ×2, Half, Pot, Max.
    pub const SMALL: [(Key, &str); 6] = [(Key::Z, "Z"), (Key::C, "C"), (Key::X, "X"), (Key::A, "A"), (Key::Q, "Q"), (Key::F, "F")];
}

/// One key of poker's table.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct PokerKey<'a> {
    /// Units. A low one is a small key.
    pub rect: Rect,
    /// The key that presses it and what is written for it (`letter`).
    pub letter: Option<(Letter, &'a str)>,
    /// Its face and its accessible name.
    pub words: &'a str,
    pub color: Color32,
    /// Flickers on and glows: Raise while chips are laid.
    pub lit: bool,
    /// Stays lit in violet: what sized the raise, or the choice made.
    pub picked: bool,
    pub enabled: bool,
}

/// The grey of the keys that are no move.
pub(in crate::shell::games) const GREY: Color32 = Color32::from_rgb(0x8b, 0x97, 0xc6);

/// Draw it. True: pressed, by the pointer or by its letter.
pub(in crate::shell::games) fn poker_key(ui: &mut egui::Ui, places: &Places, look: &PokerKey) -> bool {
    let PokerKey { rect, letter, words, lit, picked, enabled, .. } = *look;
    let area = places.area(rect);
    let big = rect.height() >= places.pick(38.0, 28.0);
    let grey = look.color == GREY;
    let own = id(("poker", letter.map_or(words, |l| l.1)));
    let response = press(ui, own, area, words, enabled);
    let typed = enabled && letter.is_some_and(|l| typed(ui, l.0));
    let round = places.len(places.pick(13.0, 11.0));
    let color = if picked && enabled { ink::VIOLET } else { look.color };
    if picked && enabled {
        ui.painter().add(light(places, area, round, 14.0, ink::VIOLET.gamma_multiply(0.4)));
    }
    let key = keys::Key {
        rect: area,
        round,
        depth: places.len(5.0),
        edge: places.len(2.0).max(1.0),
        color,
        lit: if lit { keys::Lit::Comes } else { keys::Lit::None },
        enabled,
        dead: (grey && !big).then(|| rgb(0x333b63)),
        fill: if picked && enabled { [rgb(0x1a1a47), rgb(0x142150)] } else { cap() },
    };
    let shown = key.paint(ui, places.s, &response, own.with("lit"));
    let painter = ui.painter();
    let ink_of = match () {
        _ if enabled => color,
        _ if grey && !big => rgb(0x69739e),
        _ => color.gamma_multiply(0.34),
    };
    let size = match () {
        _ if !big => places.pick(13.0, 12.5),
        _ if words.chars().count() > 10 => places.pick(16.5, 13.5),
        _ => places.pick(19.0, 16.0),
    };
    let style = mono(places, size, if big { 0.07 } else { 0.03 }, true);
    top::words(painter, shown.center(), Align2::CENTER_CENTER, shown.width() - places.len(20.0), words, &style, ink_of);
    if let Some((_, written)) = letter {
        badge(painter, places, shown, written, if enabled { color } else { rgb(0x59638c) }, ink::GROUND);
    }
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    enabled && (response.clicked() || typed)
}

/// The small keys beside poker's rack, in the order of `Places::small_keys`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum SmallKey {
    Undo,
    Clear,
    Double,
    Half,
    Pot,
    Max,
}

/// Undo, Clear, ×2 and Half, Pot, Max. `picked`: what sized the raise, which
/// stays lit. Returns the one pressed.
pub(in crate::shell::games) fn small_keys(ui: &mut egui::Ui, places: &Places, enabled: [bool; 6], picked: Option<SmallKey>) -> Option<SmallKey> {
    use SmallKey::*;
    let keys = [(Undo, "Undo"), (Clear, "Clear"), (Double, "×2"), (Half, "Half"), (Pot, "Pot"), (Max, "Max")];
    let mut pressed = None;
    for (i, rect) in places.small_keys().into_iter().enumerate() {
        let (which, words) = keys[i];
        let look = PokerKey { rect, letter: Some(letter::SMALL[i]), words, color: GREY, lit: false, picked: picked == Some(which), enabled: enabled[i] };
        if poker_key(ui, places, &look) {
            pressed = Some(which);
        }
    }
    pressed
}

/// A move's key letter.
fn letter_of(which: Move) -> (Letter, &'static str) {
    match which {
        Move::Hit => letter::HIT,
        Move::Stand => letter::STAND,
        Move::Double => letter::DOUBLE,
        Move::Split => letter::SPLIT,
        Move::Surrender => letter::SURRENDER,
    }
}

/// How long the keys take to slide aside or close up, in seconds.
const SLIDE: f64 = 0.18;

/// For this long after they change, a click does not land on a key that has
/// just come to where another one was.
const SETTLING: f64 = 0.3;

#[derive(Clone, Default)]
struct Sliding {
    shown: Vec<(Move, Rect)>,
    /// Where they stood before the last change, and when that was.
    old: Vec<(Move, Rect)>,
    since: f64,
    /// The last frame they were on the table.
    pass: u64,
}

fn sliding_id() -> egui::Id {
    egui::Id::unique("the move keys slide")
}

/// Where the keys of `can` are this frame: on their way from where they stood
/// to where `Places::moves` has them. Without `moves` (less motion) they are
/// simply there.
pub(in crate::shell::games) fn slid_moves(ui: &egui::Ui, places: &Places, can: &[Move], moves: bool) -> Vec<Rect> {
    let (now, pass) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
    let mut s: Sliding = ui.data(|d| d.get_temp(sliding_id())).unwrap_or_default();
    // Gone and back again, or another size of table: nothing slides.
    let gone = pass > s.pass + 1;
    let kinds_changed = can.len() != s.shown.len() || can.iter().any(|m| !s.shown.iter().any(|k| k.0 == *m));
    if gone {
        // Coming onto the table with a split: the others make way for it.
        let pair: Vec<Move> = can.iter().copied().filter(|&m| m != Move::Split).collect();
        let parts = can.contains(&Move::Split) && pair.iter().any(|m| !m.big());
        (s.old, s.since) = if parts { (pair.iter().copied().zip(places.moves(&pair)).collect(), now) } else { (Vec::new(), f64::NEG_INFINITY) };
    } else if kinds_changed {
        (s.old, s.since) = (s.shown.clone(), now);
    }
    let t = if moves { ((now - s.since) / SLIDE).clamp(0.0, 1.0) as f32 } else { 1.0 };
    let k = 1.0 - (1.0 - t) * (1.0 - t);
    let rects: Vec<Rect> = can
        .iter()
        .zip(places.moves(can))
        .map(|(&m, to)| match s.old.iter().find(|o| o.0 == m) {
            // Only sideways: a key at another height is another table.
            Some((_, from)) if from.top() == to.top() && from.width() == to.width() => to.translate(vec2((from.left() - to.left()) * (1.0 - k), 0.0)),
            // Split is not drawn till there is room for it between the two.
            _ if m == Move::Split && !s.old.is_empty() => Rect::from_center_size(to.center(), vec2(if k < 0.55 { 0.0 } else { to.width() * k }, to.height())),
            _ => to,
        })
        .collect();
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    s.shown = can.iter().copied().zip(rects.iter().copied()).collect();
    s.pass = pass;
    ui.data_mut(|d| d.insert_temp(sliding_id(), s));
    rects
}

/// Did this frame's click on `which` land where another key had only just
/// been? Then it was meant for that one, and nothing happens.
pub(in crate::shell::games) fn slid_under(ui: &egui::Ui, places: &Places, which: Move) -> bool {
    let Some(s) = ui.data(|d| d.get_temp::<Sliding>(sliding_id())) else { return false };
    let at = ui.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
    ui.input(|i| i.time) - s.since < SETTLING && at.is_some_and(|at| s.old.iter().any(|(m, r)| *m != which && places.area(*r).contains(at)))
}

/// A move of the hand in `rect` (units, from `Places::moves`): its name alone,
/// which is its accessible name too. Double, Split and Surrender light up as
/// they come; with a split on offer, it alone does.
pub(in crate::shell::games) fn move_button(ui: &mut egui::Ui, places: &Places, rect: Rect, which: Move, name: &str, split_offered: bool, enabled: bool) -> bool {
    let lit = if which.big() || split_offered && which != Move::Split { keys::Lit::None } else { keys::Lit::Comes };
    let (key, letter) = letter_of(which);
    // S at once; Space only after a rest.
    let spaced = which == Move::Stand && space_stands(ui, enabled && ui.is_enabled());
    let typed = enabled && typed(ui, key);
    // Not on the table yet: its key works already.
    if rect.width() < 1.0 {
        return typed;
    }
    let pressed = framed(ui, places, rect, move_color(which), which.big(), lit, name, "", letter, enabled);
    if which == Move::Stand {
        second_key(ui, places, rect, "Space", move_color(which), enabled);
    }
    pressed || typed || spaced
}

/// How far in from a button's corner the middle of its key letter sits: on the
/// corner itself, a touch in on the big table, as a chip's number sits on it.
fn corner_inset(places: &Places) -> f32 {
    places.len(places.pick(1.0, 0.0))
}

/// A key's other letter, on its top right corner.
fn second_key(ui: &egui::Ui, places: &Places, rect: Rect, words: &str, color: Color32, enabled: bool) {
    let area = places.area(rect);
    let painter = ui.painter();
    let inset = corner_inset(places);
    let at = pos2(area.right() - inset, area.top() + inset);
    let color = color.gamma_multiply(if enabled { 1.0 } else { 0.34 });
    kbd(painter, places, at, words, color, ink::GROUND);
}

/// An answer to the insurance or even money question. Both are lit; `offer`: it
/// is the thing on offer, the light runs round it and it keeps its price.
pub(in crate::shell::games) fn answer_button(ui: &mut egui::Ui, places: &Places, rect: Rect, name: &str, under: &str, enabled: bool, offer: bool) -> bool {
    let lit = if offer { keys::Lit::Comes } else { keys::Lit::Glows };
    let (key, letter) = if offer { letter::INSURE } else { letter::NO_THANKS };
    let typed = enabled && typed(ui, key);
    framed(ui, places, rect, ink::WARM, false, lit, name, under, letter, enabled) || typed
}

/// His offer to stop asking about insurance, small, over the two answers.
pub(in crate::shell::games) fn stop_button(ui: &mut egui::Ui, places: &Places, enabled: bool) -> bool {
    let [no, offer] = places.answers();
    let size = vec2(no.width() * 0.8, no.height() * 0.66);
    let rect = Rect::from_center_size(pos2((no.center().x + offer.center().x) / 2.0, no.top() - size.y * 0.5 - places.len(12.0)), size);
    framed(ui, places, rect, ink::WARM, false, keys::Lit::None, "Stop asking me", "", "", enabled)
}

/// Hit and Stand while a question waits: in their places, not to be pressed.
pub(in crate::shell::games) fn resting_keys(ui: &mut egui::Ui, places: &Places) {
    let [hit, stand] = [Move::Hit, Move::Stand].map(|m| (m, places.moves(&[m])[0]));
    move_button(ui, places, hit.1, hit.0, "Hit", false, false);
    move_button(ui, places, stand.1, stand.0, "Stand", false, false);
}

/// A way out of the table that isn't a move: a key with no light.
pub(in crate::shell::games) fn door_button(ui: &mut egui::Ui, places: &Places, rect: Rect, name: &str, under: &str, enabled: bool) -> bool {
    framed(ui, places, rect, ink::CYAN, false, keys::Lit::None, name, under, "", enabled)
}

/// A move's colour: its button's.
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
fn framed(ui: &mut egui::Ui, places: &Places, rect: Rect, color: Color32, big: bool, lit: keys::Lit, name: &str, under: &str, letter: &str, enabled: bool) -> bool {
    let area = places.area(rect);
    let response = press(ui, id(("move", name)), area, name, enabled);
    let round = places.len(places.pick(13.0, 11.0));
    let key = keys::Key { rect: area, round, depth: places.len(5.0), edge: places.len(2.0).max(1.5), color, lit, enabled, dead: None, fill: cap() };
    let shown = key.paint(ui, places.s, &response, id(("move-lit", name)));
    let painter = ui.painter();
    let alpha = if enabled { 1.0 } else { 0.34 };
    let ink_of = color.gamma_multiply(alpha);
    let size = if big { places.pick(19.0, 15.0) } else { places.pick(13.0, 10.0) };
    if under.is_empty() {
        let style = mono(places, size, if big { 0.07 } else { 0.02 }, true);
        let air = if letter.is_empty() { 6.0 } else { places.pick(20.0, 15.0) };
        top::words(painter, shown.center(), Align2::CENTER_CENTER, shown.width() - places.len(2.0 * air), name, &style, ink_of);
    } else {
        two_lines(painter, places, shown, 6.0, (name, size, 0.02), (under, places.pick(12.0, 10.5)), places.pick(5.0, 3.0), ink_of, Color32::WHITE.gamma_multiply(alpha));
    }
    if !letter.is_empty() {
        badge(painter, places, shown, letter, ink_of, ink::GROUND);
    }
    if response.has_focus() {
        painter.rect_stroke(area.expand(places.len(3.0)), round, Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() && enabled
}

/// "Ask Mr. Walrus", level with his words. `keyed`: E is his; not while he is
/// the one asking, when E answers him.
pub(in crate::shell::games) fn ask_button(ui: &mut egui::Ui, places: &Places, keyed: bool) -> bool {
    let area = places.area(places.ask());
    let response = press(ui, id("ask"), area, "Ask Mr. Walrus", true);
    let typed = keyed && typed(ui, letter::ASK.0);
    let painter = ui.painter();
    let edge = if response.hovered() { ink::AMBER } else { ink::LINE };
    painter.rect(area, places.len(11.0), rgba(0x070b_1fe6), Stroke::new(places.len(1.0).max(1.0), edge), StrokeKind::Inside);
    let mut style = mono(places, places.pick(13.0, 11.0), 0.0, false);
    // The lettering his words share.
    style.font = kit::walrus::font(style.font.size);
    top::words(painter, area.center(), Align2::CENTER_CENTER, area.width() - places.len(10.0), "Ask Mr. Walrus", &style, ink::WARM);
    if keyed {
        badge(painter, places, area, letter::ASK.1, ink::WARM, ink::GROUND);
    }
    if response.has_focus() {
        painter.rect_stroke(area.expand(3.0), places.len(11.0), Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked() || typed
}

/// A small key on the night itself: "Review".
pub(in crate::shell::games) fn pill_button(ui: &mut egui::Ui, places: &Places, area: Rect, name: &str) -> bool {
    let response = press(ui, id(name), area, name, true);
    let painter = ui.painter();
    let edge = if response.hovered() { ink::AMBER } else { ink::LINE };
    painter.rect(area, places.len(11.0), rgba(0x070b_1fe6), Stroke::new(places.len(1.0).max(1.0), edge), StrokeKind::Inside);
    let style = mono(places, places.pick(12.0, 10.5), 0.07, true);
    top::words(painter, area.center(), Align2::CENTER_CENTER, area.width() - places.len(8.0), &name.to_uppercase(), &style, ink::WARM);
    if response.has_focus() {
        painter.rect_stroke(area.expand(3.0), places.len(11.0), Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response.clicked()
}

/// The tip button: "Tip" over what it would give. A drop of a chip on the
/// Walrus does the same.
pub(in crate::shell::games) fn tip_button(ui: &mut egui::Ui, places: &Places, amount: &str) -> Response {
    let area = places.area(places.tip());
    let covered = crate::shell::playtest::covered(ui.ctx());
    let response = press(ui, id("tip"), area, &format!("Tip Mr. Walrus {amount}"), !covered);
    if covered {
        return response;
    }
    let painter = ui.painter();
    let edge = if response.hovered() { ink::AMBER } else { ink::LINE };
    painter.rect(area, places.len(places.pick(11.0, 9.0)), rgba(0x070b_1fe6), Stroke::new(places.len(1.0).max(1.0), edge), StrokeKind::Inside);
    let small = mono(places, places.pick(9.5, 8.0), 0.12, true);
    let big = mono(places, places.pick(12.0, 10.0), 0.0, false);
    top::words(painter, pos2(area.center().x, area.top() + area.height() * 0.32), Align2::CENTER_CENTER, area.width() - 4.0, "Tip", &small, ink::MUTED);
    top::words(painter, pos2(area.center().x, area.top() + area.height() * 0.68), Align2::CENTER_CENTER, area.width() - 4.0, amount, &big, ink::WARM);
    if response.has_focus() {
        painter.rect_stroke(area.expand(3.0), places.len(11.0), Stroke::new(places.len(2.0), FOCUS), StrokeKind::Outside);
    }
    response
}

#[cfg(test)]
mod corner_tests {
    use super::*;

    /// Is a key letter's little box drawn centred on `at`?
    fn box_at(shape: &Shape, at: Pos2, side: f32) -> bool {
        match shape {
            Shape::Rect(r) => r.rect.center().distance(at) < 2.0 && r.rect.height() <= side,
            Shape::Vec(all) => all.iter().any(|s| box_at(s, at, side)),
            _ => false,
        }
    }

    #[test]
    fn every_move_and_answer_wears_its_letter_on_the_corner() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for (w, h) in [(960.0, 660.0), (1280.0, 720.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let all = [Move::Hit, Move::Stand, Move::Double, Move::Split, Move::Surrender];
            let moves = places.moves(&all);
            let answers = places.answers();
            let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                for ((&which, &rect), name) in all.iter().zip(&moves).zip(["Hit", "Stand", "Double", "Split", "Surrender"]) {
                    move_button(ui, &places, rect, which, name, false, true);
                }
                answer_button(ui, &places, answers[0], "No thanks", "", true, false);
                answer_button(ui, &places, answers[1], "Insurance", "12 more", true, true);
            });
            out.textures_delta.clear();
            let side = places.len(20.0);
            for rect in moves.iter().chain(&answers) {
                let corner = places.area(*rect).min + vec2(corner_inset(&places), corner_inset(&places));
                assert!(out.shapes.iter().any(|s| box_at(&s.shape, corner, side)), "{w}x{h}: no letter on the corner of {rect:?}");
            }
        }
    }

    /// Every key that answers to the keyboard: its words stand in its middle,
    /// and the key's name is only on the badge over its top left corner.
    #[test]
    fn a_hotkey_is_on_the_corner_and_never_beside_the_words() {
        fn texts(shape: &Shape, into: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Vec(all) => all.iter().for_each(|s| texts(s, into)),
                Shape::Text(t) => into.push((t.galley.job.text.clone(), t.pos + t.galley.rect.center().to_vec2())),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1920.0, 1080.0), (3440.0, 1440.0)] {
            let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let coral = places.coral();
            let at = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(130.0, 44.0));
            let keys = [("DEAL 2,000", "SPACE", coral), ("REPEAT", "R", coral.translate(vec2(0.0, -100.0))), ("HANDS", "H", at(100.0, 100.0)), ("Ask Mr. Walrus", "E", places.ask()), ("FOLD", "Q", at(300.0, 100.0))];
            let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                go(ui, &places, "Deal 2,000", "", true, true);
                filled(ui, &places, keys[1].2, "Repeat", "", "R", true, true);
                quiet_box(ui, &places, keys[2].2, "Hands", (Letter::H, "H"), "Hands", false);
                ask_button(ui, &places, true);
                poker_key(ui, &places, &PokerKey { rect: keys[4].2, letter: Some((Letter::Q, "Q")), words: "Fold", color: ink::CYAN, lit: false, picked: false, enabled: true });
            });
            out.textures_delta.clear();
            let mut said = Vec::new();
            out.shapes.iter().for_each(|s| texts(&s.shape, &mut said));
            for (words, letter, rect) in keys {
                let area = places.area(rect);
                let label = said.iter().find(|(t, _)| t.eq_ignore_ascii_case(words)).unwrap_or_else(|| panic!("{w}x{h}: {words} is not written"));
                // A letter's width of spacing trails the last letter.
                assert!((label.1.x - area.center().x).abs() <= places.len(1.5).max(1.0), "{w}x{h}: {words} is {} off its key's middle", label.1.x - area.center().x);
                assert!(said.iter().any(|(t, at)| t == letter && (*at - area.min).length() <= places.len(6.0).max(3.0)), "{w}x{h}: {words} has no {letter} on its top left corner");
            }
        }
    }

    #[test]
    fn no_key_letter_lies_under_another_key() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let sizes = [(960.0, 660.0), (1280.0, 720.0), (1302.0, 696.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0), (960.0, 1200.0)];
        for (w, h) in sizes {
            let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0));
            for places in [Places::long(room), Places::friends(room)] {
                let moves = places.moves(&[Move::Hit, Move::Stand, Move::Double, Move::Split, Move::Surrender]);
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let inset = corner_inset(&places);
                    // What each key covers, with its lower edge.
                    let keys: Vec<Rect> = moves.iter().map(|r| {
                        let a = places.area(*r);
                        Rect::from_min_max(a.min, a.max + vec2(0.0, places.len(5.0)))
                    }).collect();
                    for (i, (rect, letter)) in moves.iter().zip(["W", "S", "D", "A", "X"]).enumerate() {
                        let a = places.area(*rect);
                        let mut letters = vec![Rect::from_center_size(a.min + vec2(inset, inset), kbd_size(ui.painter(), &places, letter))];
                        if i == 1 {
                            letters.push(Rect::from_center_size(a.right_top() + vec2(-inset, inset), kbd_size(ui.painter(), &places, "Space")));
                        }
                        for (j, key) in keys.iter().enumerate().filter(|(j, _)| *j != i) {
                            for l in &letters {
                                assert!(!l.intersects(*key), "{w}x{h}: a letter of key {i} {l:?} under key {j} {key:?}");
                            }
                        }
                    }
                });
                out.textures_delta.clear();
            }
        }
    }

    /// Double and Surrender slide aside for Split in a moment, and a click
    /// where one of them just was does not land on the key that came there.
    #[test]
    fn split_slides_in_between_and_steals_no_click() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let pair = [Move::Double, Move::Surrender];
        let three = [Move::Double, Move::Split, Move::Surrender];
        let frame = |time: f64, can: &[Move], moves: bool, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(places.rect), time: Some(time), events, ..Default::default() };
            let mut got = (Vec::new(), false);
            let mut out = ctx.run_ui(input, |ui| {
                got.0 = slid_moves(ui, &places, can, moves);
                got.1 = slid_under(ui, &places, Move::Split);
            });
            out.textures_delta.clear();
            got
        };
        let (was, to) = (places.moves(&pair), places.moves(&three));
        assert_eq!(frame(1.0, &pair, true, vec![]).0, was);
        let first = frame(1.01, &three, true, vec![]).0;
        assert_eq!((first[0], first[2]), (was[0], was[1]), "they start where they stood");
        let mid = frame(1.08, &three, true, vec![]).0;
        assert!(mid[0].left() < was[0].left() && mid[0].left() > to[0].left(), "{mid:?}");
        // A click where Double just was, on what is Split's by now.
        let at = places.area(was[0]).intersect(places.area(to[1]));
        let at = if at.is_positive() { at.center() } else { places.area(was[0]).center() };
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(1.09, &three, true, vec![egui::Event::PointerMoved(at), press(true)]);
        assert!(frame(1.1, &three, true, vec![press(false)]).1);
        assert_eq!(frame(1.25, &three, true, vec![]).0, to);
        frame(2.0, &three, true, vec![press(true)]);
        assert!(!frame(2.01, &three, true, vec![press(false)]).1, "once they stand, every click counts");
        assert_eq!(frame(2.02, &pair, false, vec![]).0, was, "with less motion they switch");
        // Dealt a pair: the two part and Split comes up between them.
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        let dealt = frame(3.0, &three, true, vec![]).0;
        assert!(dealt[0] == was[0] && dealt[2] == was[1] && dealt[1].width() < to[1].width() / 2.0, "{dealt:?}");
        assert_eq!(frame(3.3, &three, true, vec![]).0, to);
    }

    /// Why ×2 and Max are greyed stands inside their keys, at every size.
    #[test]
    fn what_a_greyed_key_says_stays_on_it() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for (w, h) in [(960.0, 660.0), (1280.0, 720.0), (1280.0, 800.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0));
            for places in [Places::long(room), Places::friends(room)] {
                let look = RackButtons { enabled: [false; 4], double_name: "Double your bet", max_name: "The most", whys: ["at the top", "too few"] };
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    rack_buttons(ui, &places, &look);
                });
                out.textures_delta.clear();
                let mut said = 0;
                for shape in &out.shapes {
                    let Shape::Text(text) = &shape.shape else { continue };
                    if !["at the top", "too few"].contains(&text.galley.text()) {
                        continue;
                    }
                    said += 1;
                    let words = text.galley.rect.translate(text.pos.to_vec2());
                    let keys = places.rack_buttons();
                    let on = keys.iter().any(|k| places.area(*k).expand(1.0).contains_rect(words));
                    assert!(on, "{w}x{h}: {:?} {words:?} off its key", text.galley.text());
                }
                assert_eq!(said, 2, "{w}x{h}");
            }
        }
    }
}

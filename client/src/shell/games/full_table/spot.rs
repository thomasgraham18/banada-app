//! A place to bet: its ring and the three side bets' arcs round it, and the
//! quiet ring of a place not yet taken. A press counts only on the shape that
//! is drawn. Whatever is picked out, under the pointer or being played, is
//! edged in purple.

use banada_core::blackjack::SideKind;
use banada_ui::tip::Tip;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Vec2};

use super::{
    draw::{self, ink, mix, rgb, rgba, EASE},
    labels::{line, mono},
    motion,
    places::{HandAt, Place, Places, FLAT},
    rack::{press, FOCUS},
    Nudge, Scene,
};
use crate::shell::games::tabletop as top;

/// How far out the arcs reach, in the ring's radii.
const IN: f32 = 1.22;
const OUT: f32 = 2.45;

/// One of the three side bets' arcs.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct TabLook<'a> {
    pub kind: SideKind,
    /// "Pairs", written in the arc, or outside it once chips lie there.
    pub name: &'a str,
    /// Its accessible name: the whole rule.
    pub says: &'a str,
    /// The chips on it; 0 is none.
    pub chips: u32,
    /// It won: what it says instead of its name ("25 to 1", "+2.5B").
    pub won: Option<&'a str>,
}

impl TabLook<'_> {
    fn full(&self) -> bool {
        self.chips > 0 || self.won.is_some()
    }
}

/// A place as it is to be drawn while betting.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct PlaceLook<'a> {
    /// The ring's accessible name ("Your bet").
    pub name: &'a str,
    /// No bet on it: its ring is dashed and says so.
    pub empty: bool,
    /// `None`: no arcs (an outer place without a bet of its own yet).
    pub tabs: Option<[TabLook<'a>; 3]>,
    pub enabled: bool,
}

/// What was clicked at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum At {
    Ring,
    /// 0 Pairs, 1 21+3, 2 the third.
    Tab(u8),
}

/// How far out arc `i`'s name stands while it is in the arc. The outer two
/// write across a slanted arc, so theirs sit nearer its middle.
fn name_at(i: usize) -> f32 {
    if i == 1 { 1.9 } else { 1.83 }
}

/// The point `r` ring radii from `c`, `t` radians round arc `i` from its
/// middle, in units.
fn round(places: &Places, c: Pos2, i: usize, t: f32, r: f32) -> Pos2 {
    let a = (-150.0 + 60.0 * i as f32).to_radians() + t;
    c + vec2(places.r * r * a.cos(), places.r * r * FLAT * a.sin())
}

/// An arc's outline in units round `c`: its outer edge, then its inner one,
/// both from the same side.
fn tab_edges(places: &Places, c: Pos2, i: usize) -> (Vec<Pos2>, Vec<Pos2>) {
    let outer = (0..=16).map(|j| round(places, c, i, -0.49 + 0.98 * j as f32 / 16.0, OUT)).collect();
    let inner = (0..=16).map(|j| round(places, c, i, -0.46 + 0.92 * j as f32 / 16.0, IN)).collect();
    (outer, inner)
}

fn tab_outline(places: &Places, c: Pos2, i: usize) -> Vec<Pos2> {
    let (mut outer, inner) = tab_edges(places, c, i);
    outer.extend(inner.into_iter().rev());
    outer
}

/// Is `p` inside this closed line?
pub(super) fn inside(line: &[Pos2], p: Pos2) -> bool {
    let mut hit = false;
    for i in 0..line.len() {
        let (a, b) = (line[i], line[(i + 1) % line.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            hit = !hit;
        }
    }
    hit
}

/// The ring's ellipse round `c` (points), `grow` of the drawing's size.
fn oval(places: &Places, c: Pos2, grow: f32, rx: f32, ry: f32) -> Vec<Pos2> {
    // The drawing's box of 100 by 87, as wide as the ring.
    let k = places.len(places.r) / 50.0 * grow;
    draw::ellipse(c, rx * k, ry * k)
}

/// The shape of the ring or an arc while betting, in points.
pub(in crate::shell::games) fn shape_of(places: &Places, place: Place, at: At) -> Vec<Pos2> {
    let c = places.ring(place);
    match at {
        At::Ring => oval(places, places.at(c), 1.0, 49.0, 42.5),
        At::Tab(i) => tab_outline(places, c, usize::from(i)).into_iter().map(|p| places.at(p)).collect(),
    }
}

/// How far a hover's colours have come in (0 to 1), in 150 ms.
fn warmth(scene: &mut Scene, id: egui::Id, on: bool) -> f32 {
    scene.motion.glide(id, pos2(f32::from(u8::from(on)), 0.0), 0.15, EASE).x
}

/// How long the pointer rests on a side bet before its box comes up.
const TIP_WAIT: f64 = 1.2;

/// Has the pointer rested on this side bet long enough for its box? The wait
/// starts again when a chip is put there, and nothing comes up while a button
/// is held (a chip in hand).
fn rested_on(ui: &egui::Ui, response: &egui::Response, chips: u32) -> bool {
    let id = response.id.with("rest");
    let (now, pass, down) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr(), ui.input(|i| i.pointer.any_down()));
    if !response.hovered() || down {
        ui.data_mut(|d| d.remove::<(f64, u32, u64)>(id));
        return false;
    }
    let since = ui.data(|d| d.get_temp::<(f64, u32, u64)>(id)).filter(|s| s.1 == chips && pass <= s.2 + 1).map_or(now, |s| s.0);
    ui.data_mut(|d| d.insert_temp(id, (since, chips, pass)));
    let left = TIP_WAIT - (now - since);
    if left > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    left <= 0.0
}

/// Draw a place and say what was clicked on it.
pub(in crate::shell::games) fn place(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, at: Place, look: &PlaceLook) -> Option<At> {
    let mut parts: Vec<At> = look.tabs.iter().flat_map(|_| (0..3).map(At::Tab)).collect();
    parts.push(At::Ring);
    let shapes: Vec<Vec<Pos2>> = parts.iter().map(|&p| shape_of(places, at, p)).collect();
    // What the pointer is on is asked last, so that it wins where the boxes
    // round the shapes lie over each other.
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let under = pointer.and_then(|p| shapes.iter().position(|s| inside(s, p)));
    let mut order: Vec<usize> = (0..parts.len()).filter(|&i| Some(i) != under).collect();
    order.extend(under);
    let mut responses = vec![None; parts.len()];
    for i in order {
        let tab = match parts[i] {
            At::Tab(t) => look.tabs.map(|tabs| tabs[usize::from(t)]),
            At::Ring => None,
        };
        let name = tab.map_or(look.name, |t| t.says);
        let response = press(ui, motion::key("place", (at, i)), Rect::from_points(&shapes[i]), name, look.enabled);
        responses[i] = Some(match tab {
            Some(tab) if Some(i) == under && rested_on(ui, &response, tab.chips) => response.tip_side_bet(tab.kind, tab.chips),
            _ => response,
        });
    }
    let mut clicked = None;
    for (i, part) in parts.iter().enumerate() {
        let Some(response) = &responses[i] else { continue };
        let on_it = |p: Option<Pos2>| p.is_none_or(|p| inside(&shapes[i], p));
        let hot = look.enabled && (response.hovered() && on_it(response.hover_pos()) || response.has_focus());
        let mut said = false;
        match part {
            At::Tab(t) => {
                let Some(tab) = look.tabs.map(|tabs| tabs[usize::from(*t)]) else { continue };
                let warm = warmth(scene, motion::key("tab", (at, *t)), hot);
                let shake = scene.motion.shake(Nudge::Label(*t).key());
                tab_face(ui.painter(), places, places.ring(at) + vec2(shake, 0.0), usize::from(*t), &tab, warm);
            }
            At::Ring => {
                let shake = scene.motion.shake(Nudge::Ring(at).key());
                let c = places.at(places.ring(at) + vec2(shake, 0.0));
                let warm = warmth(scene, motion::key("ring", at), hot);
                let held = look.empty.then(|| if at == Place::Middle { Vacant::Words("Your bet") } else { Vacant::Plus(plus_light(scene, places, at, warm)) });
                said = hot && look.empty && at != Place::Middle;
                ring(ui.painter(), places, c, 1.0, held, warm);
                if response.has_focus() {
                    let off = places.len(4.0);
                    ui.painter().add(draw::closed(draw::ellipse(c, places.len(places.r) + off, places.len(places.r * 0.87) + off), places.len(2.0), FOCUS));
                }
            }
        }
        if response.clicked() && look.enabled && on_it(response.interact_pointer_pos()) {
            clicked = Some(*part);
        }
        if said {
            let _ = response.clone().tip_in(ink::NEON, ANOTHER);
        }
    }
    clicked
}

/// The purple glow round a line.
pub(in crate::shell::games) fn glow(painter: &Painter, places: &Places, shape: &[Pos2], strength: f32) {
    for (wide, a) in [(13.0, 0.08), (8.0, 0.16), (5.0, 0.25)] {
        painter.add(draw::closed(shape.to_vec(), places.len(wide), ink::VIOLET.gamma_multiply(a * strength)));
    }
}

/// A bet ring round `c` (points), `grow` of a full one, with `warm` of the
/// purple. `held`: it is vacant, dashed, and holds this.
fn ring(painter: &Painter, places: &Places, c: Pos2, grow: f32, held: Option<Vacant>, warm: f32) {
    let k = places.len(places.r) / 50.0 * grow;
    let outer = oval(places, c, grow, 49.0, 42.5);
    let rest = if held.is_some() { rgb(0x56618c) } else { rgb(0x7482b4) };
    let edge = mix(rest, ink::VIOLET, warm);
    let width = (2.0 + warm) * k;
    painter.add(draw::filled(outer.clone(), if held.is_some() { rgba(0x0a14_3380) } else { rgb(0x0a1433) }));
    if warm > 0.0 {
        glow(painter, places, &outer, warm);
    }
    match held {
        Some(held) => {
            painter.extend(draw::dashed(&outer, 5.0 * k, 6.0 * k, width, edge));
            match held {
                Vacant::Words(words) => {
                    let style = mono(places, places.pick(13.0, 10.5), 0.06, true);
                    top::words(painter, c + vec2(0.0, 1.5 * k), Align2::CENTER_CENTER, 98.0 * k, words, &style, ink::MUTED);
                }
                Vacant::Plus(lit) => plus(painter, places, c, lit),
            }
        }
        None => {
            painter.add(draw::closed(outer, width, edge));
            painter.add(draw::closed(oval(places, c, grow, 43.0, 37.0), k, rgba(0x5d67_9250)));
        }
    }
}

fn tab_face(painter: &Painter, places: &Places, c: Pos2, i: usize, tab: &TabLook, warm: f32) {
    let rest = if tab.won.is_some() {
        ink::MINT
    } else if tab.chips > 0 {
        ink::VIOLET
    } else {
        rgb(0x4b567f)
    };
    let edge = mix(rest, ink::VIOLET, warm);
    let fill = if tab.won.is_some() { rgb(0x0f3a3b) } else { rgb(0x0b1738) };
    let (outer, inner) = tab_edges(places, c, i);
    let screen = |line: &[Pos2]| line.iter().map(|p| places.at(*p)).collect::<Vec<_>>();
    let (outer, inner) = (screen(&outer), screen(&inner));
    for j in 1..outer.len() {
        painter.add(draw::filled(vec![outer[j - 1], outer[j], inner[j], inner[j - 1]], fill));
    }
    let width = if tab.won.is_some() { 2.2 } else { 1.5 };
    painter.add(draw::closed(screen(&tab_outline(places, c, i)), places.len(width), edge));
    // The name stands in its arc until chips lie there, then just outside it.
    let full = tab.full();
    let at = round(places, c, i, 0.0, if full { OUT + 0.28 } else { name_at(i) });
    let align = match i {
        0 if full => Align2::RIGHT_CENTER,
        2 if full => Align2::LEFT_CENTER,
        _ => Align2::CENTER_CENTER,
    };
    let color = if tab.won.is_some() {
        ink::MINT
    } else if tab.chips > 0 {
        ink::VIOLET
    } else {
        ink::BODY
    };
    let style = mono(places, places.pick(12.5, 10.5), 0.02, false);
    let room = if full { 140.0 } else { places.r * 1.5 };
    line(painter, places, at.x, at.y, align, room, tab.won.unwrap_or(tab.name), &style, color);
}

/// What a side bet won stays free of the fire on the chips.
pub(in crate::shell::games) fn keep_won(scene: &mut Scene, places: &Places, at: HandAt, tabs: &[TabLook; 3]) {
    let c = places.hand_ring(at.first());
    for (i, won) in tabs.iter().enumerate().filter_map(|(i, t)| Some((i, t.won?))) {
        let half = vec2(places.label(places.pick(12.5, 10.5)) * 0.34 * won.chars().count() as f32, places.len(places.r * 0.24));
        let out = [-1.0, 0.0, 1.0][i] * half.x;
        scene.auras.keep_clear(places.at(round(places, c, i, 0.0, OUT + 0.28)) + vec2(out, 0.0), half * 1.15);
    }
}

/// Where the name of arc `i` round `c` lies once chips are in it, in units: a
/// little generous.
pub(in crate::shell::games) fn name_box(places: &Places, c: Pos2, i: usize, name: &str) -> Rect {
    let size = places.label(places.pick(12.5, 10.5)) / places.s;
    let (w, h) = (0.65 * size * name.chars().count() as f32, size);
    let at = round(places, c, i, 0.0, OUT + 0.28);
    let x = at.x - w * [1.0, 0.5, 0.0][i];
    Rect::from_min_size(pos2(x, at.y - h / 2.0), vec2(w, h))
}

/// The flames of a bet rise over the names round it: each is written once more on top of them. `full`: chips lie in it. Call
/// it after `Scene::burn`.
pub(in crate::shell::games) fn name_over(painter: &Painter, places: &Places, scene: &Scene, c: Pos2, i: usize, name: &str, full: bool) {
    if !scene.auras.hot() {
        return;
    }
    let at = round(places, c, i, 0.0, if full { OUT + 0.28 } else { name_at(i) });
    let style = mono(places, places.pick(12.5, 10.5), 0.02, false);
    let align = match i {
        0 if full => Align2::RIGHT_CENTER,
        2 if full => Align2::LEFT_CENTER,
        _ => Align2::CENTER_CENTER,
    };
    let write = |off: Vec2, color| line(painter, places, at.x + off.x, at.y + off.y, align, if full { 140.0 } else { places.r * 1.5 }, name, &style, color);
    for k in 0..8 {
        write(Vec2::angled(k as f32 * std::f32::consts::TAU / 8.0) * 1.6, ink::GROUND);
    }
    write(Vec2::ZERO, Color32::WHITE);
}

/// What a vacant ring holds.
#[derive(Clone, Copy)]
enum Vacant<'a> {
    Words(&'a str),
    /// The neon plus for another hand, `lit` 0 (at rest) to 1 (a chip on it).
    Plus(f32),
}

/// What the pointer says on a plus.
const ANOTHER: &str = "Play another hand";

/// How lit the plus at `at` is: a little more under the pointer, most with a
/// chip of yours brought near; at rest it breathes.
fn plus_light(scene: &Scene, places: &Places, at: Place, hot: f32) -> f32 {
    let near = scene.heap.held.as_ref().map_or(0.0, |h| (1.5 - h.at.distance(places.ring(at)) / (2.0 * places.r)).clamp(0.0, 1.0));
    let breath = if scene.moves() { 0.06 * (scene.now() * 2.2).sin() as f32 } else { 0.0 };
    (0.55 * hot).max(near) + breath
}

/// A plus of bent neon tube round `c`: a soft halo, the tube and its bright
/// middle.
fn plus(painter: &Painter, places: &Places, c: Pos2, lit: f32) {
    let k = places.len(places.r) / 50.0;
    let glow = 0.6 + 0.4 * lit.clamp(0.0, 1.0);
    let bar = |wide: f32, color: Color32| {
        for size in [vec2(26.0 + wide, wide), vec2(wide, 26.0 + wide)] {
            painter.rect_filled(Rect::from_center_size(c, size * k), wide * k / 2.0, color);
        }
    };
    for (wide, a) in [(15.0, 0.05), (11.0, 0.08), (8.0, 0.14)] {
        bar(wide, ink::NEON.gamma_multiply(a * (0.5 + lit.max(0.0))));
    }
    bar(5.0, ink::NEON.gamma_multiply(glow));
    bar(2.2, ink::NEON_CORE.gamma_multiply(glow));
}

/// A place not yet taken: a dashed, smaller ring with a neon plus in it, or
/// why it is `closed`. True: clicked.
pub(in crate::shell::games) fn add_hand(ui: &mut egui::Ui, places: &Places, scene: &Scene, at: Place, name: &str, enabled: bool, closed: Option<&str>) -> bool {
    let c = places.at(places.ring(at));
    let points = oval(places, c, 0.82, 49.0, 42.5);
    let response = press(ui, motion::key("add-hand", at), Rect::from_points(&points), name, enabled);
    let on_it = |p: Option<Pos2>| p.is_none_or(|p| inside(&points, p));
    let hot = enabled && closed.is_none() && (response.has_focus() || response.hovered() && on_it(response.hover_pos()));
    let warm = f32::from(u8::from(hot));
    let held = closed.map_or_else(|| Vacant::Plus(plus_light(scene, places, at, warm)), Vacant::Words);
    ring(ui.painter(), places, c, 0.82, Some(held), warm);
    let response = if hot && closed.is_none() { response.tip_in(ink::NEON, ANOTHER) } else { response };
    if response.has_focus() {
        ui.painter().add(draw::closed(oval(places, c, 0.82, 53.0, 46.0), places.len(2.0), FOCUS));
    }
    response.clicked() && enabled && on_it(response.interact_pointer_pos())
}

/// The ring of a hand being played, or played: nothing is pressed on it.
/// `turn`: it is the one to act, and glows.
pub(in crate::shell::games) fn hand_ring(ui: &egui::Ui, places: &Places, at: HandAt, turn: bool, name: &str) {
    let c = places.at(places.hand_ring(at));
    ring(ui.painter(), places, c, 1.0, None, f32::from(u8::from(turn)));
    top::named(ui, Rect::from_center_size(c, vec2(places.len(places.r * 2.0), places.len(places.r * 1.74))), name);
}

/// The arcs that have side bets, round the first hand of a place, once the
/// cards are out.
pub(in crate::shell::games) fn still_tabs(ui: &egui::Ui, places: &Places, at: HandAt, tabs: &[TabLook; 3]) {
    let c = places.hand_ring(at.first());
    for (i, tab) in tabs.iter().enumerate().filter(|(_, t)| t.full()) {
        tab_face(ui.painter(), places, c, i, tab, 0.0);
        let shape: Vec<Pos2> = tab_outline(places, c, i).into_iter().map(|p| places.at(p)).collect();
        top::named(ui, Rect::from_points(&shape), tab.says);
    }
}

/// The box round a side bet's spot, in units.
pub(in crate::shell::games) fn tab_box(places: &Places, at: HandAt, i: usize) -> Rect {
    Rect::from_points(&tab_outline(places, places.hand_ring(at.first()), i))
}

/// The electric purple glow round a side bet's spot that has won.
pub(in crate::shell::games) fn won_glow(painter: &egui::Painter, places: &Places, at: HandAt, i: usize) {
    let c = places.hand_ring(at.first());
    let shape: Vec<Pos2> = tab_outline(places, c, i).into_iter().map(|p| places.at(p)).collect();
    for (wide, strong) in [(14.0, 0.14), (8.0, 0.3), (3.0, 1.0)] {
        painter.add(egui::Shape::closed_line(shape.clone(), egui::Stroke::new(places.len(wide).max(1.0), ink::NEON.gamma_multiply(strong))));
    }
}

/// The time left for a move, running round a bet ring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Clock {
    /// Of the whole turn, 1 to 0.
    pub left: f32,
    /// The last five seconds: coral.
    pub low: bool,
}

/// What is written in your ring at poker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Inside<'a> {
    /// Chips lie there.
    Nothing,
    YourBet,
    /// What you put in that is in the pot by now.
    InPot(&'a str),
}

/// Your ring at poker.
#[derive(Clone, Copy)]
pub(in crate::shell::games) struct YourRing<'a> {
    /// Its accessible name ("Your bet: 40").
    pub name: &'a str,
    pub inside: Inside<'a>,
    /// You are to play.
    pub turn: bool,
    /// Chips are laid that aren't bet yet.
    pub building: bool,
    /// It takes a chip.
    pub enabled: bool,
    pub clock: Option<Clock>,
}

fn time_left(painter: &Painter, places: &Places, c: Pos2, r: f32, clock: Clock) {
    let k = places.len(r) / 50.0;
    let to = std::f32::consts::TAU * clock.left.clamp(0.0, 1.0);
    if to > 0.0 {
        let color = if clock.low { ink::CORAL } else { ink::MINT };
        painter.add(egui::Shape::line(draw::arc(c, 49.0 * k, 42.5 * k, 0.0, to, 60), egui::Stroke::new(7.0 * k, color)));
    }
}

/// Draw your ring. True: pressed. Shake it with `Nudge::Ring(Place::Middle)`;
/// its chips are `Pile::Bet(Place::Middle)` at `Spot::Bet(Place::Middle)`.
pub(in crate::shell::games) fn your_ring(ui: &mut egui::Ui, places: &Places, scene: &mut Scene, look: &YourRing) -> bool {
    let shape = shape_of(places, Place::Middle, At::Ring);
    let response = press(ui, motion::key("your-ring", 0), Rect::from_points(&shape), look.name, look.enabled);
    let on_it = |p: Option<Pos2>| p.is_none_or(|p| inside(&shape, p));
    // Under the pointer, or under a chip of your stack.
    let carried = scene.heap.held.as_ref().is_some_and(|h| inside(&shape, places.at(h.at)));
    let hot = look.enabled && (response.hovered() && on_it(response.hover_pos()) || response.has_focus() || carried);
    let warm = warmth(scene, motion::key("your-ring", 1), hot);
    let shake = scene.motion.shake(Nudge::Ring(Place::Middle).key());
    let c = places.at(places.ring(Place::Middle) + vec2(shake, 0.0));
    let k = places.len(places.r) / 50.0;
    let painter = ui.painter();
    let outer = oval(places, c, 1.0, 49.0, 42.5);
    let lit = if look.turn { 1.0 } else { warm };
    let edge = if look.building { ink::AMBER } else { mix(rgb(0x7482b4), ink::VIOLET, lit) };
    painter.add(draw::filled(outer.clone(), rgb(0x0a1433)));
    if look.building {
        for (wide, a) in [(13.0, 0.08), (8.0, 0.16), (5.0, 0.25)] {
            painter.add(draw::closed(outer.clone(), places.len(wide), ink::AMBER.gamma_multiply(a)));
        }
    } else if lit > 0.0 {
        glow(painter, places, &outer, lit);
    }
    painter.add(draw::closed(outer, (2.0 + lit.max(f32::from(u8::from(look.building)))) * k, edge));
    painter.add(draw::closed(oval(places, c, 1.0, 43.0, 37.0), k, rgba(0x5d67_9250)));
    // `y` of the drawing's box of 100 by 87.
    let write = |y: f32, size: f32, words: &str, color| {
        let style = mono(places, size * places.r / 50.0, 0.04, true);
        top::words(painter, c + vec2(0.0, (y - 43.5) * k), Align2::CENTER_CENTER, 86.0 * k, words, &style, color);
    };
    match look.inside {
        Inside::Nothing => {}
        Inside::YourBet if places.small => {
            write(33.0, 19.0, "Your", ink::MUTED);
            write(56.0, 19.0, "bet", ink::MUTED);
        }
        Inside::YourBet => write(45.0, 13.0, "Your bet", ink::MUTED),
        Inside::InPot(amount) => {
            let (y, under, big, little) = places.pick((36.0, 57.0, 21.0, 13.0), (33.0, 59.0, 25.0, 18.0));
            write(y, big, amount, ink::WARM);
            write(under, little, "in pot", ink::MUTED);
        }
    }
    if let Some(clock) = look.clock {
        time_left(painter, places, c, places.r, clock);
    }
    if response.has_focus() {
        let off = places.len(4.0);
        painter.add(draw::closed(draw::ellipse(c, places.len(places.r) + off, places.len(places.r * 0.87) + off), places.len(2.0), FOCUS));
    }
    look.enabled && response.clicked() && on_it(response.interact_pointer_pos())
}

/// The ring round a buddy's bet at poker (`at`: 0 to 4), faint until it is to
/// play.
pub(in crate::shell::games) fn seat_ring(painter: &Painter, places: &Places, at: usize, turn: bool, clock: Option<Clock>) {
    let c = places.at(places.poker_seat(at).bet);
    let r = places.seat_ring_box(at).width() / 2.0;
    let k = places.len(r) / 50.0;
    let mut painter = painter.clone();
    if !turn {
        painter.multiply_opacity(0.5);
    }
    let outer = draw::ellipse(c, 49.0 * k, 42.5 * k);
    painter.add(draw::filled(outer.clone(), rgb(0x0a1433)));
    if turn {
        glow(&painter, places, &outer, 1.0);
    }
    let (width, edge) = if turn { (3.0, ink::VIOLET) } else { (2.0, rgb(0x7482b4)) };
    painter.add(draw::closed(outer, width * k, edge));
    if let Some(clock) = clock {
        time_left(&painter, places, c, r, clock);
    }
}

/// The quiet ring round a friend's bet at `c` (units).
pub(in crate::shell::games) fn friend_ring(painter: &Painter, places: &Places, c: Pos2) {
    let half = places.friend_ring();
    let points = draw::ellipse(places.at(c), places.len(half.x), places.len(half.y));
    let fade = |c: Color32| c.gamma_multiply(0.55);
    painter.add(draw::filled(points.clone(), fade(rgb(0x0a1433))));
    painter.add(draw::closed(points, places.len(places.pick(1.2, 1.0)), fade(rgb(0x7482b4))));
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn a_side_bets_name_stands_clear_inside_its_arc() {
        let ctx = egui::Context::default();
        crate::shell::games::kit::setup(&ctx);
        for (w, h) in [(960.0, 624.0), (960.0, 1164.0), (1920.0, 1044.0)] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
                let c = places.ring(Place::Right);
                let style = mono(&places, places.pick(12.5, 10.5), 0.02, false);
                for (i, name) in [(0, "Pairs"), (2, "Bounty")] {
                    let size = ui.painter().layout_no_wrap(name.into(), style.font.clone(), ink::BODY).size() / places.s;
                    let at = round(&places, c, i, 0.0, name_at(i));
                    // The capitals' box, a point of air round it.
                    let half = vec2(size.x / 2.0 + 1.0, size.y * 0.3 + 1.0);
                    for corner in [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)] {
                        let p = at + half * corner;
                        assert!(inside(&tab_outline(&places, c, i), p), "{w}x{h} {name}: {p:?} is on the edge");
                    }
                }
            });
            out.textures_delta.clear();
        }
    }
}

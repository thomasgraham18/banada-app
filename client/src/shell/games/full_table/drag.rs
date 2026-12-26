//! Dragging chips: one from the rack onto a spot, or a bet off the table. A
//! click stays a click: nothing is in hand until the pointer has moved.
//!
//! It knows no rule. The screen says which spots take a chip (by trying the
//! same press a click makes) and does what was dropped.

use eframe::egui::{self, vec2, CursorIcon, Painter, Pos2};

use crate::services::card_sounds::{self, Cue};

use super::{
    chips,
    draw::{self, ink, rgba, Xf},
    flights::{Flight, Pile},
    places::{Place, Places, Spot, Width},
    spot::{self, At},
    Scene,
};

/// How far the pointer goes before it is a drag and no longer a click (the
/// same as egui's).
const SLACK: f32 = 6.0;
/// Chips let go where they do nothing go home.
const HOME_MS: f32 = 240.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Held {
    /// A chip of the rack.
    Chip(usize),
    /// The chips bet at a spot, so many of them.
    Bet(Place, At, u64),
}

#[derive(Clone, Debug)]
pub(super) struct Drag {
    held: Held,
    origin: Pos2,
    at: Pos2,
    /// It has moved: something is in hand.
    moving: bool,
}

/// What the table has that can be dragged, and where it can go.
pub(in crate::shell::games) struct Draggable<'a> {
    /// Are presses taken at all?
    pub open: bool,
    /// The rack's chips as written on them.
    pub labels: &'a [&'a str],
    /// The bets that lie there.
    pub bets: &'a [(Place, At, u64)],
    /// The spots that take rack chip `i`.
    pub takes: &'a dyn Fn(usize) -> Vec<(Place, At)>,
    /// Every spot on the table: a bet let go on another one stays.
    pub spots: &'a [(Place, At)],
    /// A chip let go on Mr. Walrus tips him.
    pub tips: bool,
}

/// What was let go where it does something. `from`: where.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) enum Dropped {
    /// Rack chip `chip` on a spot that takes it.
    Put { chip: usize, place: Place, at: At, from: Spot },
    /// The chips of a spot, off the table.
    Off { place: Place, at: At, from: Spot },
    /// Rack chip `chip` let go on a spot that won't have it.
    Refused { chip: usize, place: Place, at: At },
    /// The top chip of a spot, worth `chip`, off by a right click.
    Peel { place: Place, at: At, chip: u32 },
    /// Rack chip `chip` let go on Mr. Walrus.
    Tip { chip: usize, from: Spot },
}

/// The pile that lies at a spot, and how wide it is.
pub(in crate::shell::games) fn pile_at(place: Place, at: At) -> (Pile, Spot, Width) {
    match at {
        At::Ring => (Pile::Bet(place), Spot::Bet(place), Width::BET),
        At::Tab(i) => (Pile::Side(place, i), Spot::Tab(place, i), Width::SIDE),
    }
}

/// A point of the screen as a place a flight can leave from.
fn held_at(places: &Places, p: Pos2) -> Spot {
    let u = (p - places.rect.min) / places.s;
    Spot::Held(u.x.round() as i32, u.y.round() as i32)
}

/// Nothing else lies over the table here.
fn ours(ui: &egui::Ui, p: Pos2) -> bool {
    ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id())
}

fn under(places: &Places, spots: &[(Place, At)], p: Pos2) -> Option<(Place, At)> {
    spots.iter().copied().find(|&(place, at)| spot::inside(&spot::shape_of(places, place, at), p))
}

impl Scene {
    /// What is picked up at a spot: at poker what isn't bet yet.
    fn lies(&self, place: Place, at: At) -> (Pile, Spot, Width) {
        self.unbet.filter(|_| at == At::Ring).map_or_else(|| pile_at(place, at), |(spot, width)| (Pile::Laid, spot, width))
    }

    /// How much of this pile is in hand, and so not on the table.
    pub(super) fn held(&self, pile: Pile) -> Option<u64> {
        match &self.drag {
            Some(Drag { held: Held::Bet(place, at, n), moving: true, .. }) if self.lies(*place, *at).0 == pile => Some(*n),
            _ => None,
        }
    }

    /// Follow the pointer and light the spots that take what is in hand. Call
    /// it after the spots are drawn and before their chips. What is in hand is
    /// drawn by `finish`.
    pub fn drag(&mut self, ui: &egui::Ui, places: &Places, look: &Draggable) -> Option<Dropped> {
        let right = ui.input(|i| i.pointer.secondary_clicked().then(|| i.pointer.interact_pos()).flatten());
        if let Some(p) = right.filter(|&p| look.open && ui.is_enabled() && ours(ui, p)) {
            let lies: Vec<_> = look.bets.iter().filter(|b| b.2 > 0).map(|b| (b.0, b.1)).collect();
            if let Some((place, at)) = under(places, &lies, p) {
                let n = look.bets.iter().find(|b| (b.0, b.1) == (place, at)).map_or(0, |b| b.2);
                let chip = chips::top(n, &self.flights.values) as u32;
                self.drag = None;
                return Some(Dropped::Peel { place, at, chip });
            }
        }
        let (pressed, down, pointer) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos()));
        if pressed && look.open && ui.is_enabled() {
            self.drag = pointer.filter(|&p| ours(ui, p)).and_then(|p| {
                let chip = (0..look.labels.len()).find(|&i| places.at(places.rack_chip(i)).distance(p) <= places.len(places.rack_d) / 2.0);
                let held = match chip {
                    // Not yours yet.
                    Some(i) if self.locks.shut(i) => return None,
                    Some(i) => Held::Chip(i),
                    None => {
                        let lies: Vec<_> = look.bets.iter().filter(|b| b.2 > 0).map(|b| (b.0, b.1)).collect();
                        let (place, at) = under(places, &lies, p)?;
                        let n = look.bets.iter().find(|b| (b.0, b.1) == (place, at))?.2;
                        Held::Bet(place, at, n)
                    }
                };
                Some(Drag { held, origin: p, at: p, moving: false })
            });
        }
        if self.drag.is_none() && look.open && ui.is_enabled() {
            // A bet that lies there can be picked up.
            let over = ui.input(|i| i.pointer.hover_pos()).filter(|&p| ours(ui, p));
            if over.is_some_and(|p| look.bets.iter().any(|&(place, at, n)| n > 0 && under(places, &[(place, at)], p).is_some())) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        let drag = self.drag.as_mut()?;
        if let Some(p) = pointer {
            let was = drag.moving;
            drag.at = p;
            drag.moving |= p.distance(drag.origin) > SLACK;
            if drag.moving && !was {
                // Chips leave the table or the rack.
                card_sounds::play(Cue::Bet, ui.input(|i| i.time));
            }
        }
        let Drag { held, at: p, moving, .. } = *drag;
        if !down || !look.open {
            self.drag = None;
            return if moving { self.let_go(places, look, held, p, look.open) } else { None };
        }
        // Closed from the press on, before it has moved.
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if moving {
            if let Held::Chip(i) = held {
                light(ui.painter(), places, &(look.takes)(i), p);
                if look.tips {
                    zone(ui.painter(), places, tips_him(places, p));
                }
            }
        }
        None
    }

    /// A click that is on no chip of the rack and no spot: the picked chip is
    /// put down.
    pub fn clicked_away(&self, ui: &egui::Ui, places: &Places, chips: usize, spots: &[(Place, At)]) -> bool {
        let at = ui.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
        at.is_some_and(|p| {
            let chip = (0..chips).any(|i| places.at(places.rack_chip(i)).distance(p) <= places.len(places.rack_d) / 2.0 + 1.0);
            !chip && under(places, spots, p).is_none()
        })
    }

    fn let_go(&mut self, places: &Places, look: &Draggable, held: Held, p: Pos2, open: bool) -> Option<Dropped> {
        let from = held_at(places, p);
        match held {
            Held::Chip(chip) => {
                if let Some((place, at)) = under(places, &(look.takes)(chip), p).filter(|_| open) {
                    return Some(Dropped::Put { chip, place, at, from });
                }
                if look.tips && tips_him(places, p) {
                    return Some(Dropped::Tip { chip, from });
                }
                // Back into the rack.
                let amount = self.flights.values.get(chip).copied().unwrap_or(0);
                let home = Flight::new(amount, from, Spot::Rack(chip as u8), self.now);
                self.flights.fly(home.widths(Width::RACK, Width::RACK).ms(HOME_MS));
                under(places, look.spots, p).filter(|_| open).map(|(place, at)| Dropped::Refused { chip, place, at })
            }
            Held::Bet(place, at, amount) => {
                let (pile, spot, width) = self.lies(place, at);
                // On a spot (its own or another) it goes back where it was.
                if open && under(places, look.spots, p).is_none() {
                    return Some(Dropped::Off { place, at, from });
                }
                self.put_back_from(pile, from, spot, width, amount);
                None
            }
        }
    }

    /// Chips in hand go back onto the pile they came from.
    pub fn put_back_from(&mut self, pile: Pile, from: Spot, to: Spot, width: Width, amount: u64) {
        let flight = Flight::new(amount, from, to, self.now);
        self.flights.fly(flight.widths(width, width).onto(pile).ms(HOME_MS));
    }

    /// Chips dragged off go from the hand to the rack.
    pub fn taken_from(&mut self, pile: Pile, from: Spot, width: Width, amount: u64) {
        self.flights.take_back(pile, self.now);
        let flight = Flight::new(amount, from, Spot::RackMiddle, self.now);
        self.flights.fly(flight.widths(width, Width::BACK).ms(HOME_MS));
    }

    /// The chip or pile in hand, over everything.
    /// Where the chips in your hand are, in points, and how far across.
    pub(super) fn in_hand(&self, places: &Places) -> Option<(Pos2, f32)> {
        self.drag.as_ref().filter(|d| d.moving).map(|d| (d.at, places.len(places.width(Width::BET))))
    }

    pub(super) fn paint_held(&self, ui: &egui::Ui, places: &Places, say: &dyn Fn(u64) -> String, label: &[String]) {
        let Some(Drag { held, at, moving: true, .. }) = self.drag.clone() else { return };
        let painter = ui.painter();
        let (shapes, across) = match held {
            Held::Chip(i) => {
                let d = places.len(places.rack_d) * 1.05;
                (chips::face(painter, self.look.chips, at, d, i, label.get(i).map_or("", |s| s)), d)
            }
            Held::Bet(place, spot, amount) => {
                let d = places.len(places.width(self.lies(place, spot).2));
                let shapes = chips::pile(painter, self.look.chips, at, d, places.small, &chips::stack(amount, &self.flights.values), &say(amount));
                (shapes, d)
            }
        };
        // Its shadow on the table: it is in the air.
        painter.add(draw::filled(draw::ellipse(at + vec2(0.0, across * 0.3), across * 0.46, across * 0.34), rgba(0x0206_1566)));
        draw::paint(painter, shapes, Xf { shift: vec2(0.0, -across * 0.08), ..Xf::about(at) });
    }
}

/// The spot the chip in hand is over, if it takes it, lit purple.
fn light(painter: &Painter, places: &Places, takes: &[(Place, At)], p: Pos2) {
    let Some((place, at)) = under(places, takes, p) else { return };
    let shape = spot::shape_of(places, place, at);
    let fill = rgba(0x1230_63a0);
    match at {
        At::Ring => {
            painter.add(draw::filled(shape.clone(), fill));
        }
        // An arc is not convex: filled strip by strip.
        At::Tab(_) => {
            let half = shape.len() / 2;
            for j in 1..half {
                painter.add(draw::filled(vec![shape[j - 1], shape[j], shape[shape.len() - 1 - j], shape[shape.len() - j]], fill));
            }
        }
    }
    spot::glow(painter, places, &shape, 1.0);
    painter.add(draw::closed(shape, places.len(3.0), ink::VIOLET));
}

/// Does a chip let go at `p` tip him: on the Walrus, or on the Tip box?
fn tips_him(places: &Places, p: Pos2) -> bool {
    [places.tip_zone(), places.tip()].iter().any(|r| places.area(*r).contains(p))
}

/// While a chip is in hand the Tip box beside his window lights up, brighter
/// while the chip would tip him. Nothing is laid over him.
fn zone(painter: &Painter, places: &Places, over: bool) {
    // All of it stays in the gap between his window and the table's edge.
    let area = places.area(places.tip()).expand(places.len(1.0));
    let color = if over { ink::AMBER } else { ink::VIOLET };
    let round = places.len(places.pick(11.0, 9.0));
    painter.rect_stroke(area.expand(places.len(2.0)), round, egui::Stroke::new(places.len(if over { 4.0 } else { 2.0 }), color.gamma_multiply(0.35)), egui::StrokeKind::Outside);
    painter.rect_stroke(area, round, egui::Stroke::new(places.len(2.0), color), egui::StrokeKind::Outside);
}

//! Arrange: moving what stands in the yard about, on Home itself, with a tray
//! of everything owned. Drag a thing to a place, or click it and then a place.
//! Nothing of this is kept: each change is saved as it is made.

use banada_ui::{
    self as kit,
    scene::{self, spots::Spot, Layout, Mark, Placed, Stage},
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Response, Sense, Stroke, StrokeKind,
    Vec2,
};

use super::yard::{Look, Yard};
use crate::{
    games::{
        finishes,
        yard::{self as rules, Change, Thing},
    },
    shell::{Nav, Page},
};

/// The mode's own state.
#[derive(Default)]
pub struct Arranging {
    /// Clicked, and waiting for a place to be clicked.
    picked: Option<Thing>,
    held: Option<Held>,
}

/// A thing on its way with the mouse.
#[derive(Clone)]
struct Held {
    thing: Thing,
    /// From the pointer to the thing's foot.
    grab: Vec2,
    from_tray: bool,
}

impl Arranging {
    /// What is dragged just now.
    pub fn held(&self) -> Option<&Thing> {
        self.held.as_ref().map(|h| &h.thing)
    }

    /// Let go of what is dragged, leaving it where it was. False: nothing was.
    pub fn drop_held(&mut self) -> bool {
        self.held.take().is_some()
    }

    fn moving(&self) -> Option<&Thing> {
        self.held().or(self.picked.as_ref())
    }
}

/// The part of the ground that answers for a place, in the village's units:
/// small enough that no two meet.
const FOOT: Vec2 = vec2(88.0, 58.0);
const FOOT_UP: f32 = 14.0;
/// A dragged thing goes to a place this near, in the village's units (and
/// never less than this many points).
const REACH: f32 = 130.0;
const LEAST_REACH: f32 = 40.0;
/// A thing in the tray, and between two.
const TILE: Vec2 = vec2(58.0, 68.0);
const GAP: f32 = 4.0;
const PAD: f32 = 12.0;
const HEADER: f32 = 46.0;
/// The narrowest tray with its title and the button side by side.
const BESIDE: f32 = 268.0;
/// The narrowest one with the button under the title, and its header.
const STACKED: (f32, f32) = (206.0, 70.0);
/// The title's height there.
const TITLE: f32 = 26.0;

fn foot(layout: &Layout, spot: Spot) -> Pos2 {
    let at = scene::spot(spot);
    layout.to_screen(at.group, at.x, at.y)
}

fn foot_box(layout: &Layout, spot: Spot) -> Rect {
    Rect::from_center_size(
        foot(layout, spot) - vec2(0.0, FOOT_UP * layout.scale),
        FOOT * layout.scale,
    )
}

/// What stands at a place, not counting what was picked up.
fn occupant<'a>(yard: &Yard<'a>, spot: Spot) -> Option<&'a Thing> {
    yard.standing
        .iter()
        .find(|(t, at)| *at == spot && yard.held != Some(t))
        .map(|(t, _)| t)
}

fn can_go(
    yard: &Yard,
    things: &[&banada_core::stall::Thing],
    moving: Option<&Thing>,
    spot: Spot,
) -> bool {
    moving.is_some_and(|thing| rules::can_go(yard.igloo, things, thing, spot))
}

/// The place a dragged thing goes to if it is let go now.
fn aimed(
    layout: &Layout,
    yard: &Yard,
    things: &[&banada_core::stall::Thing],
    held: &Held,
    pointer: Pos2,
) -> Option<Spot> {
    let at = pointer + held.grab;
    let reach = (REACH * layout.scale).max(LEAST_REACH);
    Spot::ALL
        .iter()
        .copied()
        .filter(|spot| {
            foot(layout, *spot).distance(at) <= reach
                && can_go(yard, things, Some(&held.thing), *spot)
        })
        .min_by(|a, b| {
            foot(layout, *a)
                .distance_sq(at)
                .total_cmp(&foot(layout, *b).distance_sq(at))
        })
}

fn colour(spot: Spot) -> Color32 {
    if spot.is_free() {
        kit::pal::amber()
    } else {
        kit::pal::cyan()
    }
}

/// The free places on the ground, under everything; and, while a thing is being
/// moved, every place that would take it.
pub fn ground<'a>(
    stage: &mut Stage<'a>,
    arranging: &Arranging,
    yard: &Yard<'a>,
    things: &[&banada_core::stall::Thing],
    pointer: Option<Pos2>,
) {
    let layout = stage.layout;
    let target = arranging
        .held
        .as_ref()
        .zip(pointer)
        .and_then(|(held, p)| aimed(layout, yard, things, held, p));
    let moving = arranging.moving();
    for &spot in Spot::ALL {
        let there = occupant(yard, spot);
        let lit = can_go(yard, things, moving, spot);
        if !lit && there.is_some() {
            continue;
        }
        let mark = match moving {
            Some(_)
                if target == Some(spot)
                    || (there.is_some() && there == arranging.picked.as_ref()) =>
            {
                Mark::Aimed
            }
            Some(_) if lit => Mark::Lit,
            Some(_) => Mark::Barred,
            None => Mark::Free,
        };
        let mut rect = scene::marker_rect(layout, spot);
        // Round what stands there, to show from under it.
        if there.is_some() {
            rect = rect.expand2(rect.size() * 0.2);
        }
        stage.lay(move |painter| scene::paint_marker(painter, rect, colour(spot), mark));
    }
}

/// What a thing is called.
fn name(yard: &Yard, thing: &Thing) -> String {
    match thing {
        Thing::Own(finishes::Thing::Item(item)) => item.label().to_owned(),
        Thing::Own(finishes::Thing::Decor(decor)) => decor.label().to_owned(),
        Thing::Stall(id) => yard
            .stall
            .entry(id)
            .map_or_else(|| id.clone(), |e| e.thing.name.clone()),
    }
}

/// The thing whose picture is at `point`, the nearest to the front, else the
/// free place drawn there.
fn under(layout: &Layout, yard: &Yard, point: Pos2) -> Option<Spot> {
    let pictured = yard
        .standing
        .iter()
        .filter(|(thing, spot)| {
            yard.look(thing)
                .is_some_and(|look| yard.rect(layout, thing, look, *spot).contains(point))
        })
        .map(|(_, spot)| *spot)
        .max_by(|a, b| a.at().1.total_cmp(&b.at().1));
    pictured.or_else(|| {
        Spot::ALL.iter().copied().find(|spot| {
            occupant(yard, *spot).is_none() && scene::marker_rect(layout, *spot).contains(point)
        })
    })
}

/// A click on a place: moves what was picked there, or picks who is there.
fn click(
    arranging: &mut Arranging,
    yard: &Yard,
    things: &[&banada_core::stall::Thing],
    spot: Spot,
) -> Option<Change> {
    let there = occupant(yard, spot);
    match arranging.picked.take() {
        Some(picked) if there == Some(&picked) => None,
        Some(picked) if rules::can_go(yard.igloo, things, &picked, spot) => {
            Some(Change::Move(picked, spot))
        }
        _ => {
            arranging.picked = there.cloned();
            None
        }
    }
}

/// The places to click and drag, their names, the tray and what is dragged.
/// `plates`: where names stand already. `shop`: the Snow Market is open.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    arranging: &mut Arranging,
    yard: &Yard,
    things: &[&banada_core::stall::Thing],
    layout: &Layout,
    plates: &[Placed],
    shop: bool,
) -> Option<Nav> {
    let (pointer, pressed_at) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.press_origin()));
    let mut clicked = None;
    let mut dragged = None;
    // The pictures: under the places' own boxes, which come first.
    let all = ui.interact(
        layout.scene,
        ui.scope_id().with("arrange"),
        Sense::click_and_drag(),
    );
    all.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Unknown, true, "Your yard"));
    let at_pointer = |at: Option<Pos2>| at.and_then(|p| under(layout, yard, p));
    if all.clicked() {
        clicked = at_pointer(pointer);
    }
    if all.drag_started() {
        dragged = at_pointer(pressed_at);
    }
    for (n, &spot) in Spot::ALL.iter().enumerate() {
        let there = occupant(yard, spot);
        let words = match (there, rules::belongs(spot)) {
            (Some(thing), _) => format!("Move {}", name(yard, thing)),
            (None, Some(own)) => format!("Place of {}", name(yard, &Thing::Own(own))),
            (None, None) => format!(
                "New place {}",
                Spot::FREE
                    .iter()
                    .position(|s| *s == spot)
                    .map_or(n, |i| i + 1)
            ),
        };
        let response = ui.interact(
            foot_box(layout, spot).intersect(layout.scene),
            ui.scope_id().with(("place", n)),
            Sense::click_and_drag(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                there.is_some() && there == arranging.picked.as_ref(),
                &words,
            )
        });
        let response = response.on_hover_cursor(if there.is_some() {
            CursorIcon::Grab
        } else {
            CursorIcon::PointingHand
        });
        if response.clicked() {
            clicked = Some(spot);
        }
        if response.drag_started() {
            dragged = Some(spot);
        }
    }
    let mut change = clicked.and_then(|spot| click(arranging, yard, things, spot));
    if let (Some(spot), Some(press)) = (dragged, pressed_at) {
        if let Some(thing) = occupant(yard, spot) {
            arranging.held = Some(Held {
                thing: thing.clone(),
                grab: foot(layout, spot) - press,
                from_tray: false,
            });
            arranging.picked = None;
        }
    }

    let (tray, shopping) = tray(ui, arranging, yard, things, layout, shop, &mut change);
    names(ui, yard, layout, plates, tray);

    if let Some(held) = arranging.held.clone() {
        let target = pointer.and_then(|p| aimed(layout, yard, things, &held, p));
        if let Some(pointer) = pointer {
            ghost(ui, yard, layout, &held, pointer);
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if !ui.input(|i| i.pointer.primary_down()) {
            arranging.held = None;
            change = match (target, held.from_tray) {
                (Some(spot), true) => Some(Change::Out(held.thing, Some(spot))),
                (Some(spot), false) => Some(Change::Move(held.thing, spot)),
                // Back into the tray: put away.
                (None, false) if pointer.is_some_and(|p| tray.contains(p)) => {
                    Some(Change::Away(held.thing))
                }
                // Elsewhere it returns.
                _ => None,
            };
        }
        ui.ctx().request_repaint();
    }
    if change.is_some() {
        ui.ctx().request_repaint();
    }
    change.map(Nav::Yard).or(shopping)
}

/// Under each free place, whose it is; over it where a picture stands in the
/// way, and left out where there is no room for it either.
fn names(ui: &egui::Ui, yard: &Yard, layout: &Layout, plates: &[Placed], tray: Rect) {
    let font = kit::text_strong((20.0 * layout.words()).clamp(11.0, 16.0));
    let mut taken: Vec<Rect> = plates.iter().map(|p| p.rect).chain([tray]).collect();
    // What stands nearer than a place is drawn over its ground.
    let pictures = yard.standing.iter().filter_map(|(thing, at)| {
        Some((
            at.at().1,
            yard.rect(layout, thing, yard.look(thing)?, *at).shrink(4.0),
        ))
    });
    let pictures: Vec<(f32, Rect)> = pictures.collect();
    for &spot in Spot::ALL.iter().filter(|s| occupant(yard, **s).is_none()) {
        let words = rules::belongs(spot)
            .map_or_else(|| "New".to_owned(), |own| name(yard, &Thing::Own(own)));
        let galley = ui
            .painter()
            .layout_no_wrap(words, font.clone(), colour(spot));
        let marker = scene::marker_rect(layout, spot);
        let hidden = |at: &Rect| {
            pictures
                .iter()
                .any(|(y, picture)| *y > spot.at().1 && picture.intersects(*at))
        };
        let free = |at: &Rect| {
            layout.scene.contains_rect(*at)
                && !hidden(at)
                && !taken.iter().any(|t| t.intersects(*at))
        };
        let size = galley.size();
        let places = [
            marker.center_bottom(),
            marker.center_top() - vec2(0.0, size.y),
        ];
        if let Some(at) = places
            .into_iter()
            .map(|p| Rect::from_min_size(p - vec2(size.x / 2.0, 0.0), size))
            .find(free)
        {
            ui.painter().rect_filled(
                at.expand2(vec2(3.0, 0.0)),
                4.0,
                kit::look().ground.gamma_multiply(0.6),
            );
            ui.painter().galley(at.min, galley, colour(spot));
            taken.push(at);
        }
    }
}

/// "Your things": everything owned that can stand in the yard, out or away, at
/// the bottom right, clear of the places. Gives where it is.
#[allow(clippy::too_many_arguments)]
fn tray(
    ui: &mut egui::Ui,
    arranging: &mut Arranging,
    yard: &Yard,
    things: &[&banada_core::stall::Thing],
    layout: &Layout,
    shop: bool,
    change: &mut Option<Change>,
) -> (Rect, Option<Nav>) {
    let owned = rules::owned(yard.igloo, things);
    let places_end = Spot::ALL
        .iter()
        .map(|s| foot_box(layout, *s).right())
        .fold(layout.scene.left(), f32::max);
    let room = layout.scene.right() - PAD - (places_end + PAD);
    let step = TILE + vec2(GAP, GAP);
    let fit = ((room - 2.0 * PAD + GAP) / step.x).floor().max(1.0) as usize;
    let columns = fit.min(owned.len()).max(1);
    let stacked = shop && room < BESIDE;
    let (least, head) = if stacked { STACKED } else { (BESIDE, HEADER) };
    let wide = (columns as f32 * step.x - GAP + 2.0 * PAD).max(least);
    let columns = ((wide - 2.0 * PAD + GAP) / step.x).floor() as usize;
    let rows = owned.len().div_ceil(columns);
    let most = ((layout.scene.height() * 0.5 - head - 2.0 * PAD) / step.y)
        .floor()
        .max(1.0) as usize;
    let high = head + rows.min(most) as f32 * step.y + 2.0 * PAD;
    let rect = Rect::from_min_size(
        layout.scene.right_bottom() - vec2(wide + PAD, high + PAD),
        vec2(wide, high),
    );

    // It takes its own clicks: nothing behind it answers.
    ui.interact(rect, ui.scope_id().with("tray"), Sense::click_and_drag());
    ui.painter().rect_filled(rect, 12.0, kit::look().surface);
    ui.painter().rect_stroke(
        rect,
        12.0,
        Stroke::new(1.5, kit::accent()),
        StrokeKind::Inside,
    );
    let inside = rect.shrink(PAD);
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("arrange-tray")
            .max_rect(inside),
    );
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    let mut nav = None;
    let header = Rect::from_min_size(inside.min, vec2(inside.width(), head));
    let (title, beside) = if stacked {
        header.split_top_bottom_at_y(header.top() + TITLE)
    } else {
        (header, header)
    };
    ui.painter().text(
        title.left_center() - vec2(0.0, 3.0),
        Align2::LEFT_CENTER,
        "Your things",
        kit::text_strong(15.0),
        kit::pal::warm_white(),
    );
    let side = if stacked {
        egui::Layout::left_to_right(egui::Align::Min)
    } else {
        egui::Layout::right_to_left(egui::Align::Min)
    };
    let mut top = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("arrange-shop")
            .max_rect(beside)
            .layout(side),
    );
    if shop && kit::secondary_button(&mut top, "Snow Market", true) {
        nav = Some(Nav::Go(Page::SnowMarket));
    }
    ui.advance_cursor_after_rect(header);
    egui::ScrollArea::vertical()
        .id_salt("arrange-things")
        .max_height(inside.bottom() - header.bottom() - GAP)
        .show(&mut ui, |ui| {
            for row in owned.chunks(columns) {
                ui.horizontal(|ui| {
                    for (thing, out) in row {
                        let response = tile(ui, yard, thing, *out);
                        if response.clicked() {
                            arranging.picked = None;
                            *change = Some(if *out {
                                Change::Away(thing.clone())
                            } else {
                                Change::Out(thing.clone(), None)
                            });
                        }
                        if response.drag_started() {
                            arranging.picked = None;
                            arranging.held = Some(Held {
                                thing: thing.clone(),
                                grab: vec2(0.0, TILE.y / 2.0),
                                from_tray: !out,
                            });
                        }
                    }
                });
            }
        });
    (rect, nav)
}

/// One thing in the tray.
fn tile(ui: &mut egui::Ui, yard: &Yard, thing: &Thing, out: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click_and_drag());
    let name = name(yard, thing);
    let words = if out {
        format!("Put away {name}")
    } else {
        format!("Put out {name}")
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    let line = if out {
        kit::pal::mint()
    } else {
        kit::pal::muted()
    };
    let lift = if response.hovered() || response.has_focus() {
        0.18
    } else {
        0.08
    };
    ui.painter().rect_filled(
        rect,
        8.0,
        line.gamma_multiply(if out { lift } else { lift / 2.0 }),
    );
    ui.painter().rect_stroke(
        rect,
        8.0,
        Stroke::new(if out { 1.5 } else { 1.0 }, line),
        StrokeKind::Inside,
    );
    let room = Rect::from_min_size(rect.min + vec2(6.0, 4.0), vec2(TILE.x - 12.0, 46.0));
    if let Some(look) = yard.look(thing) {
        let size = match look {
            Look::Sticker(what, _) => what.size(),
            Look::Stall(_, picture) => vec2(picture.width as f32, picture.height as f32),
        };
        let size = size * (room.width() / size.x).min(room.height() / size.y);
        yard.paint(
            ui.painter(),
            look,
            Rect::from_center_size(room.center(), size),
        );
    }
    if !out {
        ui.painter()
            .rect_filled(room, 0.0, kit::look().surface.gamma_multiply(0.55));
    }
    ui.painter().text(
        pos2(rect.center().x, rect.bottom() - 10.0),
        Align2::CENTER_CENTER,
        if out { "Out" } else { "Away" },
        kit::text(11.0),
        line,
    );
    response
        .on_hover_text(name)
        .on_hover_cursor(CursorIcon::Grab)
}

/// The dragged thing under the pointer, lifted over its shadow.
fn ghost(ui: &egui::Ui, yard: &Yard, layout: &Layout, held: &Held, pointer: Pos2) {
    let Some(look) = yard.look(&held.thing) else {
        return;
    };
    let spot = held.thing.home().unwrap_or(Spot::Free1);
    let rect = yard.rect(layout, &held.thing, look, spot);
    let at = pointer + held.grab;
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("arrange-held"),
    ));
    let shadow = vec2(rect.width() * 0.45, rect.width() * 0.1);
    painter.add(egui::epaint::EllipseShape::filled(
        at,
        shadow,
        Color32::from_black_alpha(90),
    ));
    let lifted = Rect::from_min_size(
        at - vec2(rect.width() / 2.0, rect.height() + 10.0),
        rect.size(),
    );
    yard.paint(&painter, look, lifted);
}

#[cfg(test)]
mod tests {
    use banada_ui::Item;
    use eframe::egui::{Event, Modifiers, PointerButton};

    use super::*;
    use crate::{games::save::IglooSave, services::stall::Shelf};

    fn layout() -> Layout {
        Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)), 0)
    }

    #[test]
    fn no_two_places_answer_the_same_click() {
        let layout = layout();
        for (n, &a) in Spot::ALL.iter().enumerate() {
            for &b in &Spot::ALL[n + 1..] {
                assert!(
                    !foot_box(&layout, a).intersects(foot_box(&layout, b)),
                    "{a:?} and {b:?}"
                );
            }
        }
    }

    /// What the mode asks for while the pointer does `steps`, one a frame, with
    /// a sled and a campfire out.
    fn asked(steps: &[Vec<Event>]) -> Vec<Change> {
        let owned = vec![Item::Sled, Item::Campfire];
        let igloo = IglooSave {
            owned: owned.clone(),
            out: owned,
            ..Default::default()
        };
        let stall = Shelf::default();
        let standing = rules::standing(&igloo, &[]);
        let yard = Yard {
            igloo: &igloo,
            stall: &stall,
            standing: &standing,
            held: None,
            residents: &[],
            glow: banada_core::buddy::Glow::Cyan,
            time: None,
            moves: false,
        };
        let (ctx, layout) = (egui::Context::default(), layout());
        kit::setup(&ctx);
        kit::sprite::draw_no_pictures(&ctx);
        let mut arranging = Arranging::default();
        let mut changes = Vec::new();
        for (n, events) in [Vec::new()].iter().chain(steps).enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(layout.area),
                time: Some(n as f64 * 0.1),
                events: events.clone(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                if let Some(Nav::Yard(change)) =
                    show(ui, &mut arranging, &yard, &[], &layout, &[], true)
                {
                    changes.push(change);
                }
            });
            out.textures_delta.clear();
        }
        changes
    }

    fn to(at: Pos2) -> Vec<Event> {
        vec![Event::PointerMoved(at)]
    }

    fn button(pos: Pos2, pressed: bool) -> Vec<Event> {
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        }]
    }

    #[test]
    fn a_thing_is_dragged_or_clicked_to_its_new_place() {
        let layout = layout();
        let centre = |spot| foot_box(&layout, spot).center();
        let (sled, chair) = (centre(Spot::Sled), centre(Spot::Chair));
        let moved = [Change::Move(
            Thing::Own(finishes::Thing::Item(Item::Sled)),
            Spot::Chair,
        )];
        assert_eq!(
            asked(&[
                to(sled),
                button(sled, true),
                to(sled.lerp(chair, 0.5)),
                to(chair),
                button(chair, false)
            ]),
            moved
        );
        assert_eq!(
            asked(&[
                to(sled),
                button(sled, true),
                button(sled, false),
                to(chair),
                button(chair, true),
                button(chair, false)
            ]),
            moved
        );
        // Let go of on nothing, it goes back.
        let sky = layout.scene.center_top() + vec2(0.0, 100.0);
        assert_eq!(
            asked(&[to(sled), button(sled, true), to(sky), button(sky, false)]),
            []
        );
    }
}

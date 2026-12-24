//! The middle of the table: the draw pile and the top card, the way play goes,
//! the colour in play, and the words printed over them.

use banada_core::games_cards::{Card, Move};
use banada_ui::{self as kit, sprite::Pose, tokens, whiteout_art};
use eframe::egui::{self, layers::ShapeIdx, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Shape, Stroke};

use super::{hand_middle, layout::Layout, posed, words, Asking, Moving, Page, PLAYED};
use crate::shell::games::{
    full_table::labels,
    tabletop::{self as top, Type},
};

/// One line centred on `(x, y)` units, `room` units wide, named for screen
/// readers. Returns where it went, in points.
#[allow(clippy::too_many_arguments)]
pub(super) fn line(ui: &egui::Ui, at: &Layout, x: f32, y: f32, align: Align2, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    let r = labels::line(ui.painter(), &at.places, x, y, align, room, words, style, color);
    top::named(ui, r, words);
    r
}

/// DM Sans, bold, `units` high.
pub(super) fn strong(at: &Layout, units: f32) -> Type {
    Type { font: kit::text_strong(at.places.font(units)), ..labels::sans(&at.places, units) }
}

/// The two arrows round the pile, the colour's name, and who is next.
pub(super) fn way(ui: &egui::Ui, page: &Page, choosing: bool) {
    let (at, view, table) = (&page.at, page.view, page.table);
    let places = &at.places;
    let (pile, topc) = at.pile_and_top(table.over);
    let ink = whiteout_art::INKS[usize::from(view.colour) % 4];
    let (rx, ry) = (at.p(250.0, 164.0), at.p(112.0, 72.0));
    let centre = pos2(places.cx, pile.y + at.p(4.0, 2.0));
    let on = |t: f32| centre + vec2(rx * t.cos(), ry * t.sin());
    let way = if view.backwards { -1.0 } else { 1.0 };
    let painter = ui.painter();
    for half in [0.0, std::f32::consts::PI] {
        let arc = (0..=24).map(|i| places.at(on(half - 0.5 + i as f32 / 24.0))).collect();
        painter.add(Shape::line(arc, Stroke::new(places.len(2.5), ink.gamma_multiply(0.55))));
        // Its head, along the curve.
        let t = half + 0.5 * way;
        let angle = (ry * t.cos() * way).atan2(-rx * t.sin() * way);
        let turn = egui::emath::Rot2::from_angle(angle);
        let k = at.p(1.0, 0.72);
        let head = [vec2(-9.0, -10.0), vec2(9.0, 0.0), vec2(-9.0, 10.0)].map(|v| places.at(on(t) + turn * (v * k)));
        for end in head {
            painter.circle_filled(end, places.len(2.0 * k), ink);
        }
        painter.add(Shape::line(head.to_vec(), Stroke::new(places.len(4.0 * k), ink)));
    }

    let w = at.middle_wide();
    let count = format!("{} left", view.pile);
    let small = labels::sans(places, at.p(15.0, 12.5));
    line(ui, at, pile.x, pile.y + w * 0.75 + at.p(18.0, 11.0), Align2::CENTER_CENTER, 140.0, &count, &small, tokens::MUTED);
    let name = words::colour_name(view.colour);
    let style = strong(at, at.p(20.0, 15.0));
    let sign = places.len(at.p(24.0, 17.0));
    let y = pile.y + w * 0.75 + at.p(18.0, 12.0);
    let shown = line(ui, at, topc.x + at.p(14.0, 10.0), y, Align2::CENTER_CENTER, 140.0, name, &style, ink);
    let spot = Rect::from_center_size(pos2(shown.left() - sign * 0.72, shown.center().y), egui::Vec2::splat(sign));
    whiteout_art::paint_sign(ui.painter(), spot, view.colour);

    // Who is next, by name: the arrows alone only say which way.
    if !table.over && !choosing {
        let n = table.seats.len().max(1);
        let after = (view.turn + if view.backwards { n - 1 } else { 1 }) % n;
        let after = if table.your == Some(after) { "you" } else { table.seats.get(after).map_or("", |f| f.name.as_str()) };
        let x = places.cx + rx + at.p(10.0, 6.0);
        let style = labels::sans(places, at.p(14.0, 12.0));
        line(ui, at, x, centre.y, Align2::LEFT_CENTER, at.p(120.0, 80.0), &format!("Next: {after}"), &style, tokens::MUTED);
    }
}

/// Words that reach over the table's rim, which is night in every theme, get
/// the page's own ground behind them in a light one. `under`: a shape added
/// before the words; `taken`: what they took.
pub(super) fn ground(ui: &egui::Ui, at: &Layout, under: ShapeIdx, taken: Rect) {
    if ui.visuals().dark_mode {
        return;
    }
    let (p, fill) = (&at.places, ui.visuals().panel_fill.gamma_multiply(0.94));
    let around = taken.expand2(vec2(p.len(8.0), p.len(3.0)));
    ui.painter().set(under, Shape::rect_filled(around, p.len(9.0), fill));
}

/// What just happened and what to do, or how it ended.
pub(super) fn said(ui: &egui::Ui, page: &Page, lifted: Option<Card>, asking: Option<Asking>) {
    let (at, view, table) = (&page.at, page.view, page.table);
    let places = &at.places;
    let e = places.e;
    if table.over {
        let (title, won, why) = words::ending(table, view);
        let size = at.p(32.0, 21.0);
        let color = if won { tokens::MINT } else { tokens::MUTED };
        let y = at.p(280.0, 163.0) + e;
        let style = labels::mono(places, size, 0.06, true);
        line(ui, at, places.cx, y + size / 2.0, Align2::CENTER_CENTER, 600.0, &title, &style, color);
        let style = labels::sans(places, at.p(16.0, 13.0));
        let under = y + size + at.p(9.0, 5.0);
        line(ui, at, places.cx, under, Align2::CENTER_TOP, 600.0, &why, &style, tokens::TEXT);
        return;
    }
    let words = match (asking, lifted) {
        (Some(Asking::Partner(_)), _) => {
            let buddies = table.seats.iter().enumerate().all(|(i, f)| f.buddy || Some(i) == table.your);
            format!("Whose cards do you want? Click a {}.", if buddies { "buddy" } else { "player" })
        }
        (Some(Asking::Colour), _) => "Pick a colour.".to_owned(),
        (None, Some(card)) if page.mine && view.drawn == Some(card) => "You drew a card you can play. Play it or keep it.".to_owned(),
        (None, Some(card)) if page.mine => words::does(card),
        _ if page.mine && !view.hand.iter().any(|&c| view.may_play(c)) => "Nothing fits this time. Draw a card.".to_owned(),
        _ => words::told(table, view),
    };
    let size = at.p(18.0, 14.0);
    let color = if asking.is_some() { tokens::AMBER } else { tokens::TEXT };
    let y = at.p(292.0, 168.0) + e + size * 0.7;
    line(ui, at, places.cx, y, Align2::CENTER_CENTER, 600.0, &words, &labels::sans(places, size), color);
}

/// The draw pile and the top card. Returns a draw, if the pile was pressed.
pub(super) fn cards(ui: &mut egui::Ui, page: &Page, moving: &Moving) -> Option<Move> {
    let (at, view, table) = (&page.at, page.view, page.table);
    let places = &at.places;
    let (pile, topc) = at.pile_and_top(table.over);
    let w = at.middle_wide();
    let painter = ui.painter().clone();
    for j in [2.0, 1.0, 0.0] {
        let centre = pile - vec2(j * at.p(4.0, 3.0), j * at.p(3.0, 2.0));
        let (rect, pose) = posed(at, centre, w, 1.0, 0.0);
        whiteout_art::paint_halo(&painter, rect, false, pose);
        whiteout_art::paint_back(&painter, rect, pose);
    }
    let draw = page.mine && view.drawn.is_none();
    let area = places.area(Layout::card(pile, w));
    let response = ui.interact(area, ui.scope_id().with("pile"), if draw { Sense::click() } else { Sense::hover() });
    let name = format!("Draw a card, {} left", view.pile);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, draw, &name));
    let drawn = draw && response.on_hover_cursor(CursorIcon::PointingHand).clicked();

    if let Some(card) = view.top {
        let flying = moving.played.map(|since| ((page.now - since) / PLAYED).clamp(0.0, 1.0) as f32);
        let (centre, scale, angle, alpha) = match flying {
            Some(t) => {
                let p = 1.0 - (1.0 - t).powi(3);
                let from: Pos2 = view.last.map_or(topc, |l| page.seat_of(l.seat).map_or_else(|| hand_middle(at), |s| s.cards));
                (from.lerp(topc, p), 0.7 + 0.3 * p, (-14.0_f32).to_radians() * (1.0 - p), (p / 0.15).min(1.0))
            }
            None => (topc, 1.0, 0.0, 1.0),
        };
        // What it lies on, until it has arrived.
        if flying.is_some() {
            let (rect, pose) = posed(at, topc, w, 1.0, 0.0);
            whiteout_art::paint_back(&painter, rect, pose);
        }
        let (rect, pose) = posed(at, centre, w, scale, angle);
        whiteout_art::paint_halo(&painter, rect, false, Pose { alpha, ..pose });
        whiteout_art::paint_card(&painter, rect, card, false, Pose { alpha, ..pose });
        top::named(ui, places.area(Layout::card(topc, w)), &words::name(card));
    }
    drawn.then_some(Move::Draw)
}

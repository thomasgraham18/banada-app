//! The others round the table: their cards face down before them, their
//! buddies, names and clocks, what the buddies say, and what a table for the
//! pot says.

use banada_ui::{self as kit, buddy::paint_buddy, sprite::Pose, tokens, whiteout_art};
use eframe::egui::{self, pos2, vec2, Align2, Pos2};

use super::{
    layout::{Layout, Seat},
    posed,
    table::{ground, line, strong},
    words, Page,
};
use crate::shell::games::{
    at_the_table,
    full_table::{self as ft, labels},
    levels,
    tabletop::{self as top},
};

/// Cards face down fanned round `centre`: never more than nine are shown.
pub(super) fn fan(painter: &egui::Painter, at: &Layout, centre: Pos2, held: usize) {
    let (n, w) = (held.min(9), at.p(40.0, 27.0));
    for j in 0..n {
        let f = if n < 2 { 0.0 } else { j as f32 / (n - 1) as f32 - 0.5 };
        let spread = (n as f32 * w * 0.4).min(w * 2.4);
        let middle = centre + vec2(f * spread, f.abs() * at.p(10.0, 6.0));
        let (rect, pose) = posed(at, middle, w, 1.0, (f * 26.0).to_radians());
        whiteout_art::paint_halo(painter, rect, false, pose);
        whiteout_art::paint_back(painter, rect, pose);
    }
}

/// The fans of those who don't sit in the doorway.
pub(super) fn fans(ui: &egui::Ui, page: &Page) {
    for seat in 0..page.table.seats.len() {
        if let Some(s) = page.seat_of(seat).filter(|s| !s.mid) {
            fan(ui.painter(), &page.at, s.cards, page.view.counts.get(seat).copied().unwrap_or(0));
        }
    }
}

/// How seat `seat`'s buddy stands: breathing where things move, glad when it
/// has won, and giving its cards away as its temper does.
fn standing(ui: &egui::Ui, page: &Page, seat: usize, temper: banada_core::buddy::Temper) -> Pose {
    let mut pose = at_the_table(ui, page.moves);
    if page.table.over && page.table.winners.contains(&seat) {
        pose.play = pose.play.map(|(_, t)| (kit::sprite::Play::Happy, t));
    }
    words::lean(pose, page.view, seat, temper, page.table.seats.len())
}

/// The buddy of seat `seat`, its drawing's box `b` wide, feet at `foot`.
pub(super) fn buddy(ui: &egui::Ui, page: &Page, seat: usize, foot: Pos2, b: f32, flip: bool) {
    let Some(d) = page.table.seats.get(seat).and_then(|f| f.dressed.as_ref()) else { return };
    let places = &page.at.places;
    // The drawing's pictures have air in them: see `full_table::places`.
    let at = places.at(foot + vec2(0.0, 0.05 * b));
    // (The drawing's pictures face the other way from the models.)
    let pose = Pose { flip: !flip, ..standing(ui, page, seat, d.buddy.temper) };
    paint_buddy(ui.painter(), d, at, places.len(0.76 * b), pose);
}

/// Seconds left, if it is `seat` being waited for.
pub(super) fn clock(page: &Page, seat: usize) -> Option<String> {
    let left = page.table.left_ms.filter(|_| !page.table.over && page.view.turn == seat)?;
    Some(format!("{}s", left.div_ceil(1000)))
}

/// A seat's name (with the rank before a friend's buddy's own, where both
/// fit), how many cards it holds, and its clock. `top`: of the first line, in
/// units; `align` is the middle or the left edge of each line.
pub(super) fn who(ui: &egui::Ui, page: &Page, seat: usize, x: f32, top: f32, align: Align2) {
    let (at, view, table) = (&page.at, page.view, page.table);
    let places = &at.places;
    let Some(face) = table.seats.get(seat) else { return };
    let turn = !table.over && view.turn == seat;
    let name = if face.away { format!("{} (away)", face.name) } else { face.name.clone() };
    let size = at.p(17.0, 14.0);
    let style = strong(at, size);
    let color = if turn { kit::pal::cyan() } else { kit::pal::text() };
    // Kept on the page: the lower seats sit near its edges.
    let room = if align == Align2::CENTER_CENTER { (2.0 * x.min(places.vw - x) - 8.0).clamp(1.0, 170.0) } else { (places.vw - x - 8.0).clamp(1.0, 170.0) };
    // The lower seats have the player's hand beside them: clear of it at its
    // widest.
    let hand = at.hand(20, 0);
    let beside = align == Align2::CENTER_CENTER && top > hand.top();
    let room = if beside { room.min(2.0 * ((x - places.cx).abs() - (places.cx - hand.left())) - 4.0).max(1.0) } else { room };
    let middle = top + size * 0.65;
    let painter = ui.painter();
    let under = painter.add(egui::Shape::Noop);
    let mark = face.standing.as_ref().zip(face.dressed.as_ref().filter(|_| face.buddy)).map(|(s, d)| levels::rank_mark(painter, d.branch(), s, style.font.clone(), color));
    let whole = painter.layout_no_wrap(name.clone(), style.font.clone(), color).size().x;
    let mut taken = match mark.filter(|m| m.width() + whole <= places.len(room)) {
        Some(mark) => {
            let before = mark.width();
            let shift = if align == Align2::CENTER_CENTER { before / 2.0 } else { 0.0 };
            let shown = line(ui, at, x + (before - shift) / places.s, middle, align, room, &name, &style, color);
            let bar = mark.paint(painter, pos2(shown.left() - before, shown.center().y));
            levels::classified_hover(ui, bar);
            shown.with_min_x(shown.left() - before)
        }
        None => line(ui, at, x, middle, align, room, &name, &style, color),
    };
    let held = view.counts.get(seat).copied().unwrap_or(0);
    let mut count = if held == 1 { "1 card".to_owned() } else { format!("{held} cards") };
    if let Some(points) = view.points.get(seat) {
        count = format!("{count}, {points} points");
    }
    // A buddy shouts it in its own bubble.
    if held == 1 && !table.over && !(face.buddy && face.dressed.is_some()) {
        count = format!("{count}. Brrr!");
    }
    let small = at.p(15.0, 13.0);
    let color = if held < 3 { kit::pal::amber() } else { kit::pal::muted() };
    let mut y = top + size * 1.3 + small * 0.65;
    taken = taken.union(line(ui, at, x, y, align, room, &count, &labels::sans(places, small), color));
    if let Some(left) = clock(page, seat) {
        y += small * 1.3;
        taken = taken.union(line(ui, at, x, y, align, room, &left, &labels::mono(places, small, 0.0, false), kit::pal::mint()));
    }
    ground(ui, at, under, taken);
}

/// The others' buddies and names.
pub(super) fn buddies(ui: &egui::Ui, page: &Page) {
    let at = &page.at;
    for seat in 0..page.table.seats.len() {
        let Some(Seat { mid, left, foot, size, .. }) = page.seat_of(seat) else { continue };
        // (In the doorway they look to either side, in turn.)
        let n = page.table.seats.len();
        let flip = if mid { (seat + n - page.bottom) % n % 2 == 1 } else { left };
        buddy(ui, page, seat, foot, size, flip);
        if mid {
            let x = at.places.cx + at.stones() + at.p(14.0, 10.0);
            who(ui, page, seat, x, at.places.yb - at.p(66.0, 40.0), Align2::LEFT_CENTER);
        } else {
            who(ui, page, seat, foot.x, foot.y + at.p(4.0, 2.0), Align2::CENTER_CENTER);
        }
    }
}

/// What the buddies have to say: often nothing.
pub(super) fn says(ui: &egui::Ui, page: &Page, scene: &mut ft::Scene) {
    let (at, table) = (&page.at, page.table);
    let places = &at.places;
    for (seat, face) in table.seats.iter().enumerate() {
        let Some(d) = face.dressed.as_ref().filter(|_| face.buddy && Some(seat) != table.your) else { continue };
        let say = words::chat(table, page.view, seat, d.buddy.temper);
        if say.is_empty() {
            continue;
        }
        let most = at.p(190.0, 150.0);
        let s = page.seat_of(seat);
        let corner = match s {
            Some(s) if s.mid => pos2(places.cx - at.stones() - most - at.p(14.0, 8.0), places.yb - at.p(52.0, 34.0)),
            Some(s) => {
                let lean = if s.left { at.p(30.0, 20.0) } else { -at.p(30.0, 20.0) };
                let x = (s.foot.x - most / 2.0 + lean).min(places.vw - most - 8.0).max(8.0);
                // A long line starts higher, clear of the speaker.
                let more = (say.len() / 24).saturating_sub(1) as f32;
                pos2(x, s.foot.y - s.size - at.p(34.0, 26.0) - more * at.p(19.0, 16.0))
            }
            // Looking on: the one at the foot of the page.
            None => {
                let (foot, size) = at.me();
                pos2(foot.x - most / 2.0, foot.y - size - at.p(34.0, 26.0))
            }
        };
        labels::buddy_bubble_at(ui, places, scene, (corner, most), say);
    }
}

/// What a table for the pot says, at the left under the top row.
pub(super) fn pot(ui: &egui::Ui, page: &Page) {
    let (at, places) = (&page.at, &page.at.places);
    if page.host.pot.is_empty() {
        return;
    }
    let words = page.host.pot.join(" ");
    let style = labels::sans(places, at.p(15.0, 12.5));
    let corner = places.at(pos2(at.p(30.0, 14.0), at.p(96.0, 54.0)));
    let wide = places.len(at.p(280.0, 140.0));
    let r = top::paragraph(ui.painter(), corner, Align2::LEFT_TOP, wide, 7, &words, &style, tokens::MUTED);
    top::named(ui, r, &words);
}

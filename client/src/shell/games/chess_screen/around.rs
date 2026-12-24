//! Who sits across the board and on this side of it: the buddies (or Mr.
//! Walrus), their names and clocks, what they have taken, and what the one
//! across says.

use banada_core::{
    chess::{Piece, Side},
    ranks::Branch,
};
use banada_ui::{
    self as kit,
    buddy::paint_buddy,
    chess_art::{paint_piece, Moment, Set},
    sprite::{Play, Pose},
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect};

use super::{buddy_rank, clock, kind_name, name_of, now_ms, seat_of, side_name, time_left, ChessScreen, Page, Strength};
use crate::shell::games::{
    at_the_table,
    full_table::labels,
    levels,
    tabletop::{self as top, Type},
};

/// Seconds a buddy is glad about a piece it has taken.
const CHEER: f64 = 14.0 / 12.0;
/// A taken piece's picture to the square it is drawn on.
const TAKEN: f32 = 100.0 / 113.0;

/// One line of words, its `align` point at `(x, y)` units, `room` units wide.
#[allow(clippy::too_many_arguments)]
fn line(ui: &egui::Ui, page: &Page, x: f32, y: f32, align: Align2, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    let r = labels::line(ui.painter(), &page.places, x, y, align, room, words, style, color);
    top::named(ui, r, words);
    r
}

/// A name, large.
fn name_style(page: &Page, units: f32) -> Type {
    Type { font: kit::text_strong(page.at.font(units)), ..labels::sans(&page.places, units) }
}

/// The second line under a name: whose buddy it is, or what a friend does.
fn about(page: &Page, side: Side, thinking: bool) -> String {
    let seat = seat_of(page.view, side);
    let Some(face) = page.table.seats.get(seat) else { return side_name(side).to_owned() };
    let buddys_turn = page.view.end.is_none() && thinking;
    match () {
        _ if page.view.end.is_some() && face.buddy => String::new(),
        _ if face.buddy && buddys_turn => "thinking...".to_owned(),
        _ if face.buddy && page.view.strength == Strength::Walrus => "the hardest one".to_owned(),
        _ if face.buddy => face.owner.as_ref().map_or_else(|| "a buddy".to_owned(), |o| format!("{o}\u{2019}s buddy")),
        _ if face.away => "away".to_owned(),
        _ => side_name(side).to_owned(),
    }
}

/// A side's clock at `(x, y)`: the time left, or by post how long a move has.
fn timer(ui: &egui::Ui, page: &Page, side: Side, x: f32, y: f32, align: Align2) {
    let (view, game) = (page.view, page.game);
    if view.untimed {
        return;
    }
    let seat = seat_of(view, side);
    let turn = view.end.is_none() && game.position().turn() == side;
    let by_post = view.pace.by_post();
    let ms = time_left(view, game, seat, now_ms());
    let words = match () {
        _ if !by_post => clock(ms, false),
        _ if turn => format!("{} left to move", clock(ms, true)),
        _ => format!("{} a move", clock(view.pace.clock().0, true)),
    };
    let color = if turn && ms < 30_000 { kit::pal::error() } else if turn { kit::pal::cyan() } else { kit::pal::muted() };
    let size = if by_post { page.at.pick(14.0, 12.0) } else { page.at.pick(20.0, 15.0) };
    line(ui, page, x, y, align, 220.0, &words, &labels::mono(&page.places, size, 0.0, false), color);
}

/// What a side has taken, the biggest first, in a row from `(x, y)` units no
/// wider than `wide`, with how far ahead it is.
fn taken(ui: &egui::Ui, page: &Page, set: &Set, side: Side, x: f32, y: f32, wide: f32) {
    let at = &page.at;
    let mut taken = page.game.taken(side);
    taken.sort_by_key(|k| (std::cmp::Reverse(k.worth()), k.index()));
    let k = at.pick(62.0_f32, 44.0);
    let step = (k * 0.74).min((wide - k - 30.0) / taken.len().saturating_sub(1).max(1) as f32);
    let small = Set { square: at.len(k * TAKEN).round(), ..*set };
    for (i, &kind) in taken.iter().enumerate() {
        let foot = at.point(pos2(x + k / 2.0 + step * i as f32, y + k));
        paint_piece(ui.painter(), &small, Piece { side: side.other(), kind }, foot, Moment::Stand);
    }
    let lead = page.game.lead(side);
    let end = if taken.is_empty() { x } else { x + k + step * (taken.len() - 1) as f32 };
    if lead > 0 {
        let style = labels::mono(&page.places, at.pick(14.0, 12.0), 0.0, false);
        line(ui, page, end + 4.0, y + k * 0.66, Align2::LEFT_CENTER, 40.0, &format!("+{lead}"), &style, kit::pal::muted());
    }
    let words: Vec<&str> = taken.iter().map(|&k| kind_name(k)).collect();
    let said = if words.is_empty() { format!("{} has taken nothing", side_name(side)) } else { format!("{} has taken: {}", side_name(side), words.join(", ")) };
    top::named(ui, at.area(x, y, wide.max(1.0), k), &said);
}

impl ChessScreen {
    /// How a seat's buddy stands: breathing where things move, and glad for a
    /// moment after taking a piece.
    fn standing(&self, ui: &egui::Ui, page: &Page, side: Side) -> Pose {
        let mut pose = at_the_table(ui, page.table.moves);
        let now = ui.input(|i| i.time);
        let won = matches!(page.view.end, Some(banada_core::chess::End::Won { by, .. }) if by == side);
        let cheer = self.cheer.filter(|c| c.0 == side && now - c.1 < CHEER).map(|c| now - c.1);
        if let Some(t) = cheer.or_else(|| (won && self.end < 1.0).then(|| f64::from(self.end) * CHEER)) {
            pose.play = pose.play.map(|_| (Play::Happy, t));
        }
        pose
    }

    /// The buddy at `side`'s seat, its feet at `(x, y)` units, in the
    /// drawing's box `b` wide.
    #[allow(clippy::too_many_arguments)]
    fn buddy(&self, ui: &egui::Ui, page: &Page, side: Side, x: f32, y: f32, b: f32, flip: bool) {
        let seat = seat_of(page.view, side);
        let Some(face) = page.table.seats.get(seat) else { return };
        // Mr. Walrus is drawn with the room.
        if face.buddy && page.view.strength == Strength::Walrus {
            return;
        }
        let Some(dressed) = &face.dressed else { return };
        // The drawing's pictures have air in them: see `full_table::places`.
        let foot = page.at.point(pos2(x, y + 0.05 * b));
        let pose = Pose { flip, ..self.standing(ui, page, side) };
        paint_buddy(ui.painter(), dressed, foot, page.at.len(0.76 * b), pose);
    }

    /// The one across, in the doorway behind the board.
    pub(super) fn across(&self, ui: &egui::Ui, page: &Page) {
        let at = &page.at;
        self.buddy(ui, page, page.bottom.other(), at.cx, at.sill() + at.pick(6.0, 4.0), at.pick(158.0, 98.0), false);
    }

    /// Where your own side of the board begins.
    fn my_place(page: &Page) -> (f32, f32) {
        let at = &page.at;
        let x = (at.cx - at.near / 2.0 - at.pick(120.0, 78.0)).max(at.pick(86.0, 58.0));
        (x, at.top + at.depth)
    }

    /// Your own buddy at the front left.
    pub(super) fn mine(&self, ui: &egui::Ui, page: &Page) {
        let (x, y) = Self::my_place(page);
        self.buddy(ui, page, page.bottom, x, y + page.at.pick(20.0, 12.0), page.at.pick(148.0, 98.0), true);
    }

    /// A name with the rank before a friend's buddy's own, where both fit.
    #[allow(clippy::too_many_arguments)]
    fn name(&self, ui: &egui::Ui, page: &Page, side: Side, x: f32, y: f32, align: Align2, room: f32, units: f32) -> f32 {
        let seat = seat_of(page.view, side);
        let name = name_of(page.view, page.table.seats, seat);
        let style = name_style(page, units);
        let color = kit::pal::warm_white();
        let painter: &Painter = ui.painter();
        let mark = buddy_rank(page.view, page.table.seats, seat).map(|(branch, standing): (Branch, _)| levels::rank_mark(painter, branch, standing, style.font.clone(), color));
        let whole = painter.layout_no_wrap(name.clone(), style.font.clone(), color).size().x;
        let Some(mark) = mark.filter(|m| m.width() + whole <= page.at.len(room)) else {
            return line(ui, page, x, y, align, room, &name, &style, color).right();
        };
        let before = mark.width();
        // Centred names are centred with their rank.
        let shift = if align == Align2::CENTER_CENTER { before / 2.0 } else { 0.0 };
        let shown = line(ui, page, x + (before - shift) / page.at.s, y, align, room, &name, &style, color);
        let bar = mark.paint(painter, pos2(shown.left() - before, shown.center().y));
        levels::classified_hover(ui, bar);
        shown.right()
    }

    /// The names, clocks and taken pieces of both sides.
    pub(super) fn names(&self, ui: &egui::Ui, page: &Page, set: &Set) {
        let at = &page.at;
        let across = page.bottom.other();
        let thinking = self.game.position().turn() == across && !self.my_turn(page.view, page.table.your);

        let x = at.cx + at.arch + at.pick(48.0, 32.0);
        let y = at.sill() - at.pick(112.0, 66.0);
        let big = at.pick(24.0, 18.0);
        let mut right = self.name(ui, page, across, x, y + big * 0.6, Align2::LEFT_CENTER, 190.0, big);
        let small = at.pick(16.0, 13.0);
        let words = about(page, across, thinking);
        let style = labels::sans(&page.places, small);
        let mut under = y + big * 1.2 + small * 0.7;
        if !words.is_empty() {
            right = right.max(line(ui, page, x, under, Align2::LEFT_CENTER, 190.0, &words, &style, kit::pal::text()).right());
            under += small * 1.4;
        }
        timer(ui, page, across, x, under, Align2::LEFT_CENTER);
        // Beside the name, further out if the name is long.
        let past = (right - at.rect.left()) / at.s + 14.0;
        let row = (x + at.pick(122.0, 86.0)).max(past);
        taken(ui, page, set, across, row, at.sill() - at.pick(112.0, 68.0), at.pick(250.0_f32, 170.0).min(at.vw - row - 8.0));

        let (bx, by) = Self::my_place(page);
        // With a clock under it the name moves up, to keep both on the page.
        let below = by + if page.view.untimed { at.pick(26.0, 16.0) } else { at.pick(22.0, 14.0) };
        let units = at.pick(20.0, 16.0);
        self.name(ui, page, page.bottom, bx, below + units * 0.6, Align2::CENTER_CENTER, 150.0, units);
        timer(ui, page, page.bottom, bx, below + units * 1.2 + at.pick(8.0, 5.0), Align2::CENTER_CENTER);
        let lx = at.pick(28.0, 14.0);
        let tx = (bx - at.pick(90.0, 62.0)).max(lx);
        let wide = at.pick(190.0_f32, 130.0).max(at.cx - at.near / 2.0 - tx - 12.0).min(at.pick(230.0, 160.0));
        taken(ui, page, set, page.bottom, tx, by - at.pick(230.0, 158.0), wide);
    }

    /// What the one across says: buddies and Mr. Walrus talk, friends speak
    /// for themselves.
    fn says(&self, page: &Page) -> Option<&'static str> {
        let (view, table) = (page.view, page.table);
        let your = table.your?;
        table.seats.get(1 - your.min(1)).filter(|f| f.buddy)?;
        if let Some(end) = view.end {
            let won = matches!(end, banada_core::chess::End::Won { by, .. } if by == page.bottom);
            return Some(if won { "Well. That was rude." } else { "Good game." });
        }
        let mine = self.my_turn(view, table.your);
        let moves = self.game.moves();
        let took = moves.len().checked_sub(1).is_some_and(|i| super::board::taken_by(&self.game.at_ply(i), moves[i]).is_some());
        match () {
            // You moved last if it is not your turn.
            _ if took => Some(if mine { "Mine now." } else { "I needed that one." }),
            _ if !mine => None,
            _ if self.game.position().in_check(page.bottom) => Some("Check! Mind your king."),
            _ if !moves.is_empty() => Some("Your go. No hurry."),
            _ => Some("White goes first. That\u{2019}s you."),
        }
    }

    /// The bubble, left of the doorway.
    pub(super) fn bubble(&mut self, ui: &egui::Ui, page: &Page) {
        let Some(says) = self.says(page) else { return };
        let at = &page.at;
        let wide = at.pick(200.0, 152.0);
        let corner: Pos2 = pos2(at.cx - at.arch - at.pick(44.0, 28.0) - wide, at.sill() - at.pick(104.0, 64.0));
        // Mr. Walrus's letters only when it is him across the table.
        let say = if page.view.strength == Strength::Walrus { labels::bubble_at } else { labels::buddy_bubble_at };
        say(ui, &page.places, &mut self.scene, (corner, wide), says);
    }

    /// The words round the doorway's name block, for a screen reader.
    pub(super) fn walrus_named(ui: &egui::Ui, page: &Page) {
        let at = &page.at;
        let behind: Rect = Rect::from_center_size(at.point(pos2(at.cx, at.sill() - at.arch_h / 2.0)), vec2(at.len(at.arch), at.len(at.arch_h * 0.6)));
        top::named(ui, behind, "Mr. Walrus");
    }
}

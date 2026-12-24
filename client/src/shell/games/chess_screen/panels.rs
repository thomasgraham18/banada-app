//! The two cards that lie over the page: "Your army" (how the pieces move) and
//! "More", for what is seldom wanted during a game.

use banada_core::chess::{table::Play, Kind, Piece};
use banada_ui::{
    self as kit,
    chess_art::{paint_piece, Moment, Set},
};
use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{helped, kind_name, lookout, side::button, ChessScreen, Page, Panel, CLASSIC, HOW, LOOKOUT};
use crate::shell::games::{
    full_table::labels,
    room::screens::Asked,
    tabletop::{self as top, Type},
};

const KINDS: [Kind; 6] = [Kind::Pawn, Kind::Knight, Kind::Bishop, Kind::Rook, Kind::Queen, Kind::King];

/// A card `w` by `h` units in the middle of the page, its title at the top.
/// Returns its left and top edge. It keeps its own clicks.
fn card(ui: &mut egui::Ui, page: &Page, w: f32, h: f32, title: &str) -> (f32, f32) {
    let at = &page.at;
    let (x, y) = (at.cx - w / 2.0, ((at.vh - h) / 2.0).max(0.0));
    let rect = at.area(x, y, w, h);
    ui.interact(rect, ui.scope_id().with("chess-card"), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, at.len(18.0), kit::look().ground);
    painter.rect_stroke(rect, at.len(18.0), Stroke::new(1.0, kit::look().line), StrokeKind::Inside);
    let style = Type { font: kit::script(at.font(at.pick(34.0, 28.0))), ..labels::sans(&page.places, 28.0) };
    let r = top::words(painter, at.point(pos2(x + at.pick(32.0, 22.0), y + at.pick(22.0, 14.0))), Align2::LEFT_TOP, rect.width() * 0.8, title, &style, kit::pal::warm_white());
    top::named(ui, r, title);
    (x, y)
}

/// A line with a switch or a word at its end, pressed anywhere along it.
fn row(ui: &mut egui::Ui, page: &Page, rect: Rect, words: &str, on: Option<bool>) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("chess-row", words)), Sense::click());
    response.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, words),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, words),
    });
    let painter = ui.painter();
    let style = labels::sans(&page.places, page.at.pick(17.0, 14.0));
    let ink = if response.hovered() || response.has_focus() { kit::pal::warm_white() } else { kit::pal::text() };
    top::words(painter, rect.left_center(), Align2::LEFT_CENTER, rect.width() - page.at.len(80.0), words, &style, ink);
    match on {
        Some(on) => {
            let k = page.at.len(1.0).max(0.8);
            let switch = Rect::from_min_size(pos2(rect.right() - 46.0 * k, rect.center().y - 13.0 * k), vec2(46.0, 26.0) * k);
            let color = if on { kit::pal::mint() } else { kit::look().line };
            painter.rect_stroke(switch, 14.0 * k, Stroke::new(1.5 * k, color), StrokeKind::Inside);
            let knob = switch.left_center() + vec2(if on { 33.0 } else { 13.0 } * k, 0.0);
            painter.circle_filled(knob, 7.5 * k, if on { kit::pal::mint() } else { kit::pal::muted() });
        }
        None => {
            top::words(painter, rect.right_center(), Align2::RIGHT_CENTER, page.at.len(100.0), "Show me", &style, kit::pal::cyan());
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

impl ChessScreen {
    /// Every piece, what it is and how it moves.
    fn army(&mut self, ui: &mut egui::Ui, page: &Page, set: &Set) {
        let at = &page.at;
        let (cell, gap) = (at.pick(250.0, 180.0), at.pick(26.0, 14.0));
        let art = at.pick(96.0, 72.0);
        let line = art + at.pick(66.0, 56.0);
        let (side, edge) = (at.pick(32.0, 22.0), at.pick(78.0, 56.0));
        let (w, h) = (cell * 3.0 + gap * 2.0 + side * 2.0, edge + line * 2.0 + at.pick(70.0, 52.0));
        let (x, y) = card(ui, page, w, h, "Your army");
        let big = Set { square: at.len(art * 0.9).round(), ..*set };
        for (i, (kind, how)) in KINDS.into_iter().zip(HOW).enumerate() {
            let mid = x + side + (i % 3) as f32 * (cell + gap) + cell / 2.0;
            let top_of = y + edge + (i / 3) as f32 * line;
            paint_piece(ui.painter(), &big, Piece { side: page.bottom, kind }, at.point(pos2(mid, top_of + art)), Moment::Stand);
            let name = kind_name(kind);
            let name = name[..1].to_uppercase() + &name[1..];
            let strong = Type { font: kit::text_strong(at.font(at.pick(17.0, 14.0))), ..labels::sans(&page.places, 14.0) };
            let r = labels::line(ui.painter(), &page.places, mid, top_of + art + at.pick(16.0, 13.0), Align2::CENTER_CENTER, cell, &name, &strong, kit::pal::warm_white());
            top::named(ui, r, &name);
            let style = labels::sans(&page.places, at.pick(15.0, 13.0));
            let r = top::paragraph(ui.painter(), at.point(pos2(mid, top_of + art + at.pick(29.0, 24.0))), Align2::CENTER_TOP, at.len(cell), 2, how, &style, kit::pal::text());
            top::named(ui, r, how);
        }
        let words = "Trap their king so that it can\u{2019}t get away, and you win.";
        let style = labels::sans(&page.places, at.pick(17.0, 14.0));
        let r = labels::line(ui.painter(), &page.places, at.cx, y + h - at.pick(36.0, 26.0), Align2::CENTER_CENTER, w - 2.0 * side, words, &style, kit::pal::text());
        top::named(ui, r, words);
    }

    /// The switches, the offers and leaving.
    fn more(&mut self, ui: &mut egui::Ui, page: &Page) -> (Option<Play>, Option<Asked>) {
        let (view, table, at) = (page.view, page.table, &page.at);
        let (mut play, mut asked) = (None, None);
        let seat = table.your.map(|s| s.min(1)).filter(|_| view.end.is_none());
        let help = helped(view, table) && view.end.is_none();
        let classic = ui.data(|d| d.get_temp::<bool>(egui::Id::unique(CLASSIC))).unwrap_or(false);

        let (side, high, gap) = (at.pick(38.0, 26.0), at.pick(34.0, 28.0), at.pick(18.0, 12.0));
        let tall = at.pick(52.0, 40.0);
        let rows = if help { 3.0 } else { 2.0 };
        let buttons = f32::from(u8::from(seat.is_some())) + f32::from(u8::from(page.host.leave.is_some()));
        let head = at.pick(86.0, 62.0);
        let w = at.pick(550.0, 450.0);
        let h = head + rows * (high + gap) + buttons * (tall + gap) + at.pick(20.0, 12.0);
        let (x, y) = card(ui, page, w, h, "This game");
        let inner = w - 2.0 * side;
        let mut y = y + head;
        let mut next = |high: f32| {
            let rect = at.area(x + side, y, inner, high);
            y += high + gap;
            rect
        };
        if help {
            let on = lookout(ui, view);
            if row(ui, page, next(high), "Look out for me: ask before I lose a piece", Some(on)) {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(LOOKOUT), !on));
                self.pending = None;
            }
        }
        if row(ui, page, next(high), "How they move", None) {
            self.panel = Some(Panel::How);
        }
        if row(ui, page, next(high), "Classic figurines", Some(classic)) {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(CLASSIC), !classic));
        }
        let units = at.pick(15.0, 13.0);
        if let Some(seat) = seat {
            // One offer for each move of one's own: again after a move by both.
            let moves = self.game.moves().len();
            let asked_draw = self.offered.is_some_and(|at| moves.saturating_sub(at) < 2);
            // Between friends playing live, for fun.
            let can_wait = !view.untimed && !view.pot && !view.pace.by_post() && table.seats.get(1 - seat).is_some_and(|f| !f.buddy);
            let waited = self.asked_later.is_some_and(|at| moves.saturating_sub(at) < 2);
            let mut names = vec![("Offer a draw", view.offer.is_none() && !asked_draw), ("Resign", true)];
            if can_wait {
                names.insert(0, ("Carry on later", view.later.is_none() && !waited));
            }
            let all = next(tall);
            let between = at.len(at.pick(12.0, 8.0));
            let each = (all.width() - between * (names.len() - 1) as f32) / names.len() as f32;
            for (i, (name, enabled)) in names.into_iter().enumerate() {
                let rect = Rect::from_min_size(all.min + vec2((each + between) * i as f32, 0.0), vec2(each, all.height()));
                if !button(ui, page, rect, name, enabled, units) {
                    continue;
                }
                self.panel = None;
                match name {
                    "Resign" => self.asking_resign = true,
                    "Offer a draw" => (play, self.offered) = (Some(Play::OfferDraw), Some(moves)),
                    _ => (play, self.asked_later) = (Some(Play::OfferLater), Some(moves)),
                }
            }
        }
        if let Some(leave) = &page.host.leave {
            if button(ui, page, next(tall), leave.words, true, units) {
                self.panel = None;
                if leave.sure.is_some() {
                    self.asking_leave = true;
                } else {
                    asked = Some(Asked::Leave);
                }
            }
        }
        (play, asked)
    }

    /// The card that is open, if one is. A press beside it, or Escape, closes
    /// it.
    pub(super) fn card(&mut self, ui: &mut egui::Ui, page: &Page, set: &Set) -> (Option<Play>, Option<Asked>) {
        let Some(panel) = self.panel else { return (None, None) };
        let behind = ui.interact(page.at.rect, ui.scope_id().with("chess-behind"), Sense::click_and_drag());
        if behind.clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.panel = None;
            ui.ctx().request_repaint();
            return (None, None);
        }
        ui.painter().rect_filled(page.at.rect, 0.0, kit::look().ground.gamma_multiply(0.88));
        match panel {
            Panel::How => {
                self.army(ui, page, set);
                (None, None)
            }
            Panel::More => self.more(ui, page),
        }
    }
}

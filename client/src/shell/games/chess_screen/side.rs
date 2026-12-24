//! The right of the page: where the game stands and what is asked of you, the
//! moves, and the few buttons.

use banada_core::chess::table::Play;
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{board, helped, kind_name, name_of, pointing, side_of, status, worry, ChessScreen, End, Page, Panel};
use crate::shell::games::{
    full_table::labels,
    room::screens::Asked,
    tabletop::{self as top, Action, Stage},
};

/// A quiet outlined button in `rect` (points), its words `units` high.
pub(super) fn button(ui: &mut egui::Ui, page: &Page, rect: Rect, words: &str, enabled: bool, units: f32) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(("chess-button", words)), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, words));
    let hot = enabled && (response.hovered() || response.has_focus());
    let alpha = if enabled { 1.0 } else { 0.38 };
    let painter = ui.painter();
    let round = page.at.len(12.0).min(rect.height() / 3.0);
    let edge = if hot { kit::pal::cyan() } else { kit::look().line };
    painter.rect_filled(rect, round, kit::look().ground.gamma_multiply(0.8));
    painter.rect_stroke(rect, round, Stroke::new(1.0, edge.gamma_multiply(alpha)), StrokeKind::Inside);
    let ink = if hot { kit::pal::cyan() } else { kit::pal::text() };
    let style = labels::sans(&page.places, units);
    top::words(painter, rect.center(), Align2::CENTER_CENTER, rect.width() - 8.0, words, &style, ink.gamma_multiply(alpha));
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A sentence wrapped `room` units wide from `(x, y)` units. Returns where it
/// ends, in units.
#[allow(clippy::too_many_arguments)]
fn said(ui: &egui::Ui, page: &Page, x: f32, y: f32, room: f32, words: &str, style: &top::Type, color: Color32) -> f32 {
    let at = &page.at;
    let r = top::paragraph(ui.painter(), at.point(pos2(x, y)), Align2::LEFT_TOP, at.len(room), 6, words, style, color);
    top::named(ui, r, words);
    (r.bottom() - at.rect.top()) / at.s
}

/// The measures of the column.
struct Column {
    /// Its buttons' left edge and width.
    x: f32,
    w: f32,
    /// The heading's left edge and width.
    text: f32,
    wide: f32,
    /// The moves' top and height.
    moves: f32,
    tall: f32,
}

impl Column {
    fn new(page: &Page) -> Column {
        let at = &page.at;
        let x = at.cx + at.near / 2.0 + at.pick(44.0, 27.0);
        let w = at.pick(250.0_f32, 210.0).min(at.vw - x - at.pick(24.0, 12.0));
        let text = x.min(at.cx + at.far / 2.0 + at.pick(110.0, 70.0));
        Column { x, w, text, wide: at.vw - text - at.pick(20.0, 10.0), moves: at.top + at.pick(84.0, 54.0), tall: at.pick(236.0, 152.0) }
    }
}

impl ChessScreen {
    /// The question that waits for an answer, and its two answers: what each
    /// says and does.
    fn question(&self, page: &Page) -> Option<(String, [(&'static str, Answer); 2])> {
        let (view, table) = (page.view, page.table);
        let seat = table.your?.min(1);
        let other = name_of(view, table.seats, 1 - seat);
        let question = match () {
            _ if view.end.is_some() => return None,
            _ if self.asking_leave => {
                let words = page.host.leave.as_ref()?.sure.clone()?;
                (words, [("Leave", Answer::Leave), ("Stay", Answer::Never)])
            }
            _ if self.pending.is_some() => {
                let (m, warning) = self.pending?;
                (worry(&self.game, m, warning), [("Play it", Answer::Send(Play::Move(m))), ("Think again", Answer::Never)])
            }
            _ if view.offer == Some(1 - seat) => (format!("{other} offers a draw."), [("Accept", Answer::Send(Play::AcceptDraw)), ("Play on", Answer::Send(Play::DeclineDraw))]),
            _ if view.later == Some(1 - seat) => (
                format!("{other} asks to carry on later: by post, 3 days a move."),
                [("Carry on later", Answer::Send(Play::AcceptLater)), ("Play on", Answer::Send(Play::DeclineLater))],
            ),
            _ if self.asking_resign => ("Resign this game?".to_owned(), [("Yes, resign", Answer::Send(Play::Resign)), ("Play on", Answer::Never)]),
            _ => return None,
        };
        Some(question)
    }

    /// The lines under the heading: why a try was no move, and what became of
    /// an offer of one's own.
    fn notes(&self, page: &Page) -> Vec<(String, Color32)> {
        let (view, table) = (page.view, page.table);
        let mut notes = Vec::new();
        let passed = self.game.moves().len().checked_sub(1).and_then(|i| {
            let m = self.game.moves()[i];
            board::taken_by(&self.game.at_ply(i), m).filter(|t| t.0 != m.to)
        });
        let amber = kit::pal::amber();
        match () {
            _ if self.refused.is_some() => notes.extend(self.refused.map(|r| (r.to_owned(), amber))),
            _ if view.end.is_some() && !view.counts => notes.push(("Too short to count.".to_owned(), amber)),
            _ if passed.is_some() => notes.push(("En passant: a pawn that has just jumped two squares can be taken as if it had moved one.".to_owned(), amber)),
            _ => {}
        }
        if let Some(seat) = table.your.map(|s| s.min(1)).filter(|_| view.end.is_none()) {
            let other = name_of(view, table.seats, 1 - seat);
            let since = self.offered.map(|at| self.game.moves().len().saturating_sub(at));
            let words = match () {
                _ if view.later == Some(seat) => Some("You asked to carry on later.".to_owned()),
                _ if view.offer == Some(seat) => Some("You offered a draw.".to_owned()),
                _ if since.is_some_and(|n| n <= 2) => Some(format!("{other} wants to play on.")),
                _ => None,
            };
            notes.extend(words.map(|w| (w, kit::pal::muted())));
        }
        notes
    }

    /// The heading, or the question in its place. Returns where it ends, in
    /// units.
    fn standing_words(&mut self, ui: &mut egui::Ui, page: &Page, column: &Column, play: &mut Option<Play>, asked: &mut Option<Asked>) -> f32 {
        let (view, table, at) = (page.view, page.table, &page.at);
        let mut y = at.top + at.pick(6.0, 2.0);
        if let Some((words, answers)) = self.question(page) {
            let style = top::Type { font: kit::text_strong(at.font(at.pick(18.0, 14.0))), ..labels::sans(&page.places, 14.0) };
            y = said(ui, page, column.text, y, column.wide, &words, &style, kit::pal::amber()) + at.pick(10.0, 6.0);
            let tall = at.pick(38.0, 30.0);
            for (name, answer) in answers {
                if button(ui, page, at.area(column.x, y, column.w, tall), name, true, at.pick(15.0, 13.0)) {
                    match answer {
                        Answer::Send(send) => {
                            if matches!(send, Play::Move(_)) {
                                self.selected = None;
                            }
                            *play = Some(send);
                        }
                        Answer::Leave => *asked = Some(Asked::Leave),
                        Answer::Never => self.selected = None,
                    }
                    (self.pending, self.asking_resign, self.asking_leave) = (None, false, false);
                }
                y += tall + at.pick(8.0, 5.0);
            }
            return y;
        }

        let hint = view.hint.filter(|_| self.my_turn(view, table.your)).and_then(|sq| self.game.position().at(sq));
        let turn = self.game.position().turn();
        let (words, color, units) = match hint {
            Some(piece) => {
                let temper = table.your.and_then(|s| table.seats.get(s)).and_then(|f| f.dressed.as_ref()).map(|d| d.buddy.temper);
                (pointing(temper, kind_name(piece.kind)), kit::pal::mint(), at.pick(18.0, 14.0))
            }
            None => {
                let color = match view.end {
                    None if self.game.position().in_check(turn) => Color32::from_rgb(0xff, 0x8a, 0x9d),
                    Some(End::Won { by, .. }) if table.your.is_some_and(|s| side_of(view, s) == by) => kit::pal::mint(),
                    _ => kit::pal::cyan(),
                };
                (status(view, &self.game, table.your, table.seats), color, at.pick(24.0, 18.0))
            }
        };
        let style = top::Type { font: kit::text_strong(at.font(units)), ..labels::sans(&page.places, units) };
        y = said(ui, page, column.text, y, column.wide, &words, &style, color);
        for (words, color) in self.notes(page) {
            y = said(ui, page, column.text, y + 6.0, column.wide, &words, &labels::sans(&page.places, at.pick(14.0, 12.5)), color);
        }
        y
    }

    /// The moves so far in two columns, the latest at the foot.
    fn move_list(&self, ui: &mut egui::Ui, page: &Page, rect: Rect) {
        let at = &page.at;
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("chess-move-list").max_rect(rect).layout(egui::Layout::top_down(Align::Min)));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        if self.words.is_empty() {
            let style = labels::sans(&page.places, at.pick(17.0, 14.0));
            let r = top::paragraph(child.painter(), rect.min, Align2::LEFT_TOP, rect.width(), 4, "Click a piece, then where it goes.", &style, kit::pal::text());
            top::named(&child, r, "Click a piece, then where it goes.");
            return;
        }
        let font = kit::mono(at.label(at.pick(16.0, 13.5)));
        let number = at.len(at.pick(34.0, 26.0));
        egui::ScrollArea::vertical().id_salt("chess-moves").max_height(rect.height()).min_scrolled_height(rect.height()).auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = at.len(at.pick(7.0, 4.0));
            for (i, pair) in self.words.chunks(2).enumerate() {
                let (row, _) = ui.allocate_exact_size(vec2(rect.width() - 10.0, font.size * 1.2), Sense::hover());
                let half = (row.width() - number) / 2.0;
                let cell = |x: f32, words: String, color: Color32| {
                    ui.painter().text(pos2(row.left() + x, row.center().y), Align2::LEFT_CENTER, words, font.clone(), color);
                };
                cell(0.0, (i + 1).to_string(), kit::pal::muted());
                for (side, word) in pair.iter().enumerate() {
                    let latest = i * 2 + side + 1 == self.words.len();
                    cell(number + half * side as f32, word.clone(), if latest { kit::pal::cyan() } else { kit::pal::text() });
                }
                top::named(ui, row, &format!("{}. {}", i + 1, pair.join(" ")));
            }
        });
    }

    /// The whole column.
    pub(super) fn column(&mut self, ui: &mut egui::Ui, page: &Page) -> (Option<Play>, Option<Asked>) {
        let (view, table, at) = (page.view, page.table, &page.at);
        let column = Column::new(page);
        let (mut play, mut asked) = (None, None);
        let under = self.standing_words(ui, page, &column, &mut play, &mut asked);

        let top_of_moves = (under + at.pick(16.0, 10.0)).max(column.moves);
        let foot = column.moves + column.tall;
        let tall = (foot - top_of_moves).max(at.pick(60.0, 36.0));
        let pad = at.pick(8.0, 2.0);
        self.move_list(ui, page, at.area(column.x - pad, top_of_moves, column.w + pad, tall));

        let mut y = (top_of_moves + tall).max(foot) + at.pick(20.0, 12.0);
        let (high, gap, units) = (at.pick(46.0, 38.0), at.pick(10.0, 7.0), at.pick(15.0, 13.0));
        let mut next = |high: f32| {
            let rect = at.area(column.x, y, column.w, high);
            y += high + gap;
            rect
        };
        if view.end.is_some() {
            if page.host.again {
                let rect = next(at.pick(74.0, 58.0));
                let stage = Stage::new(ui.ctx(), at.rect);
                let again = Action::new("Play again", "a new game", kit::pal::coral()).shows("Again").lit().sizes(at.pick(27.0, 20.0), at.pick(14.5, 12.5));
                if top::action_button(ui, &stage, rect, &again, table.moves) {
                    asked = Some(Asked::Again);
                }
            }
            if page.host.copy && button(ui, page, next(high), "Copy result", true, units) {
                asked = Some(Asked::CopyResult);
            }
        } else {
            if let Some(seat) = table.your.filter(|_| helped(view, table)) {
                let moved = self.game.moves().len() > usize::from(side_of(view, seat) == super::Side::Black);
                if button(ui, page, next(high), &format!("Take back \u{b7} {}", view.backs_left), view.backs_left > 0 && moved, units) {
                    play = Some(Play::TakeBack);
                }
                let may = view.hints_left > 0 && view.hint.is_none() && self.my_turn(view, table.your);
                if button(ui, page, next(high), &format!("What would you do? \u{b7} {}", view.hints_left), may, units) {
                    play = Some(Play::Hint);
                }
            }
            if button(ui, page, next(high), "More", true, units) {
                self.panel = Some(Panel::More);
            }
        }
        // What a table for the pot plays for.
        for words in &page.host.pot {
            let style = labels::sans(&page.places, at.pick(14.0, 12.0));
            y = said(ui, page, column.x, y, column.w, words, &style, kit::pal::text()) + 6.0;
        }
        (play, asked)
    }
}

/// What an answer to a question does.
#[derive(Clone, Copy)]
enum Answer {
    Send(Play),
    /// Leave the table.
    Leave,
    /// Nothing: the question goes.
    Never,
}

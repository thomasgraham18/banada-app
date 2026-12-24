//! Kings of the Ice: chess at the friends' table and against the buddies. The
//! room does the seats, saving and sending; this draws the rules' `View` and
//! hands back a `Play`.

mod board;
#[cfg(feature = "ui-testing")]
mod states;
#[cfg(test)]
mod tests;

use std::time::{SystemTime, UNIX_EPOCH};

use banada_core::{
    buddy::{Buddy, Standing, Temper},
    chess::{
        san,
        table::{Pace, Play, Strength, View},
        warn, Draw, End, Game, How, Kind, Move, Piece, Refused, Side, Square, Warning,
    },
    ranks::Branch,
};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    chess_art::{paint_piece, King, Moment, Set},
    mono, space, text, text_strong,
};
use eframe::egui::{self, pos2, vec2, CursorIcon, RichText, Role, Sense, Vec2, WidgetInfo};
use serde_json::{json, Value};

use self::board::{Geometry, Scene, Tap};
use super::{
    levels,
    room::screens::{Screen, SeatFace, Seated},
};

#[cfg(feature = "ui-testing")]
pub(in crate::shell) use states::{open as test_open, STATES as TEST_STATES};

const GAP: f32 = 16.0;
/// The narrowest the side panel goes before the squares shrink.
const PANEL_MIN: f32 = 212.0;
const PANEL_MAX: f32 = 300.0;

/// Seconds: a capture the first time a kind of piece takes, later ones, and
/// with a live clock nearly out.
const FIRST_CAPTURE: f32 = 1.5;
const CAPTURE: f32 = 0.7;
const HURRIED: f32 = 0.3;
const SLIDE: f32 = 0.22;
const SPECIAL: f32 = 0.55;
const END_SCENE: f32 = 1.8;
const SHIVER: f32 = 0.8;

/// What the host picks before a table opens.
#[derive(Default)]
struct Choices {
    strength: usize,
    side: usize,
    pace: usize,
}

/// "How they move": a line a piece.
const HOW: [&str; 6] = [
    "Pawn: ahead; takes slantwise.",
    "Knight: an L, and it jumps.",
    "Bishop: any way slantwise.",
    "Rook: any way straight.",
    "Queen: straight or slantwise.",
    "King: one step. Keep it safe!",
];

/// What "Look out for me" asks before `m`.
fn worry(game: &Game, m: Move, warning: Warning) -> String {
    match warning {
        Warning::MateNext => "That lets them checkmate you next move. Play it anyway?".to_owned(),
        Warning::Loose(at) => {
            let kind = game
                .position()
                .after(m)
                .at(at)
                .map_or("piece", |p| kind_name(p.kind));
            format!("Your {kind} on {at} can be taken there. Play it anyway?")
        }
    }
}

/// The buddy points at a piece, never at where it should go.
fn pointing(temper: Option<Temper>, kind: &str) -> String {
    match temper {
        Some(Temper::Sleepy) => format!("\"Mm... the {kind}, maybe.\""),
        Some(Temper::Brave) => format!("\"Send in that {kind}!\""),
        Some(Temper::Chatty) => format!("\"Ooh, ooh! Look at your {kind}!\""),
        Some(Temper::Gremlin) => format!("\"Poke them with the {kind}. Hehe.\""),
        _ => format!("\"I've been peeking. Try your {kind}.\""),
    }
}

/// A game on this PC against a buddy that isn't Mr. Walrus: help is allowed.
fn helped(view: &View, table: &Seated) -> bool {
    let other = table.your.and_then(|s| table.seats.get(1 - s.min(1)));
    view.untimed && view.strength != Strength::Walrus && other.is_some_and(|f| f.buddy)
}

/// "Look out for me": on for Go easy until switched.
fn lookout(ui: &egui::Ui, view: &View) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::unique("chess-lookout")))
        .unwrap_or(view.strength == Strength::Easy)
}

const STRENGTHS: [Strength; 4] = [
    Strength::Easy,
    Strength::Own,
    Strength::Hard,
    Strength::Walrus,
];
const PACES: [Pace; 6] = [
    Pace::Standard,
    Pace::Quick,
    Pace::Long,
    Pace::Day1,
    Pace::Day3,
    Pace::Day7,
];

pub struct ChessScreen {
    choices: Choices,
    /// The game as last seen, and its move list in words.
    game: Game,
    words: Vec<String>,
    seen: bool,
    /// How many moves have been shown; the next one may be moving.
    shown: usize,
    /// How far the move at `shown` is, and how long it takes.
    progress: f32,
    takes: f32,
    /// A test picture: the move stays where it is.
    held: bool,
    /// Kinds of piece that have captured: their second show is shorter.
    captured: Vec<Kind>,
    selected: Option<Square>,
    dragging: bool,
    /// A pawn waiting to be told what to become.
    promoting: Option<(Square, Square)>,
    /// The move just dropped by hand: it needs no slide.
    dropped: Option<Move>,
    /// Why the last try was not a move.
    refused: Option<&'static str>,
    asking_resign: bool,
    /// The number of moves when the player last offered a draw.
    offered: Option<usize>,
    /// The same for carrying on later.
    asked_later: Option<usize>,
    /// A move "Look out for me" is asking about.
    pending: Option<(Move, Warning)>,
    /// "How they move" is open in place of the move list.
    how: bool,
    check: f32,
    end: f32,
}

impl Default for ChessScreen {
    fn default() -> Self {
        ChessScreen {
            // "Their own game", and a surprise for the side.
            choices: Choices {
                strength: 1,
                ..Default::default()
            },
            game: Game::new(),
            words: Vec::new(),
            seen: false,
            shown: 0,
            progress: 0.0,
            takes: 0.0,
            held: false,
            captured: Vec::new(),
            selected: None,
            dragging: false,
            promoting: None,
            dropped: None,
            refused: None,
            asking_resign: false,
            offered: None,
            asked_later: None,
            pending: None,
            how: false,
            check: 1.0,
            end: 0.0,
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The side a seat plays.
fn side_of(view: &View, seat: usize) -> Side {
    if seat == view.white {
        Side::White
    } else {
        Side::Black
    }
}

fn seat_of(view: &View, side: Side) -> usize {
    match side {
        Side::White => view.white,
        Side::Black => 1 - view.white,
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::White => "White",
        Side::Black => "Black",
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Pawn => "pawn",
        Kind::Knight => "knight",
        Kind::Bishop => "bishop",
        Kind::Rook => "rook",
        Kind::Queen => "queen",
        Kind::King => "king",
    }
}

/// What a seat is called: Mr. Walrus sits in for a buddy when asked for.
fn name_of(view: &View, seats: &[SeatFace], seat: usize) -> String {
    match seats.get(seat) {
        Some(f) if f.buddy && view.strength == Strength::Walrus => "Mr. Walrus".to_owned(),
        Some(f) => f.name.clone(),
        None => "A friend".to_owned(),
    }
}

/// Whose rank stands before a seat's name: a friend's buddy's, when the name
/// shown is that buddy's own.
fn buddy_rank<'a>(
    view: &View,
    seats: &'a [SeatFace],
    seat: usize,
) -> Option<(Branch, &'a Standing)> {
    let face = seats
        .get(seat)
        .filter(|f| f.buddy && view.strength != Strength::Walrus)?;
    Some((face.dressed.as_ref()?.branch(), face.standing.as_ref()?))
}

/// The one line that says where the game stands.
fn status(view: &View, game: &Game, your: Option<usize>, seats: &[SeatFace]) -> String {
    let name = |side: Side| name_of(view, seats, seat_of(view, side));
    let mine = your.map(|s| side_of(view, s));
    if let Some(end) = view.end {
        return match end {
            End::Won { by, how } => {
                let loser = by.other();
                let won = if mine == Some(by) {
                    "You won.".to_owned()
                } else {
                    format!("{} won.", name(by))
                };
                let lost = |did: &str, you_did: &str| match mine {
                    Some(s) if s == loser => format!("You {you_did}. {won}"),
                    _ => format!("{} {did}. {won}", name(loser)),
                };
                match how {
                    How::Checkmate => format!("Checkmate. {won}"),
                    How::Resigned => lost("resigned", "resigned"),
                    How::Time => lost("ran out of time", "ran out of time"),
                    How::Left => lost("left", "left"),
                }
            }
            End::Drawn(draw) => match draw {
                Draw::Stalemate => "Stalemate: no move left, so it's a draw.",
                Draw::Threefold => "Draw: the same position three times.",
                Draw::FiftyMoves => "Draw: fifty moves with nothing taken.",
                Draw::TooFewPieces => "Draw: not enough pieces left to win.",
                Draw::Agreed => "Draw agreed.",
                Draw::TimeButNoMate => "Time ran out, but nobody could mate: a draw.",
            }
            .to_owned(),
        };
    }
    let turn = game.position().turn();
    let check = if game.position().in_check(turn) {
        "Check! "
    } else {
        ""
    };
    if mine == Some(turn) {
        return format!("{check}Your move.");
    }
    let face = seats.get(seat_of(view, turn));
    match face {
        _ if mine.is_none() => format!("{check}{} to move.", name(turn)),
        Some(f) if f.buddy => format!("{check}{} is thinking.", name(turn)),
        Some(f) if f.away => format!("{check}{} is away. Waiting.", name(turn)),
        _ => format!("{check}Waiting for {}.", name(turn)),
    }
}

/// "4:05", "1:00:00", or by post "2 days 4 h".
fn clock(ms: u64, by_post: bool) -> String {
    let secs = ms.div_ceil(1000);
    if by_post {
        return match () {
            _ if secs >= 86_400 => format!("{} d {} h", secs / 86_400, secs % 86_400 / 3600),
            _ if secs >= 3600 => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
            _ => format!("{} min", secs.div_ceil(60)),
        };
    }
    match () {
        _ if secs >= 3600 => format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60),
        _ => format!("{}:{:02}", secs / 60, secs % 60),
    }
}

/// A seat's time now.
fn time_left(view: &View, game: &Game, seat: usize, now: u64) -> u64 {
    let running = view.end.is_none() && seat_of(view, game.position().turn()) == seat;
    let left = view.left_ms[seat.min(1)];
    if running {
        left.min(view.deadline.saturating_sub(now))
    } else {
        left
    }
}

/// The square's side, for the room there is.
fn square_for(room: Vec2) -> f32 {
    let fit = (room.y / 8.0).min((room.x - GAP - PANEL_MIN) / 8.0);
    ((fit / 4.0).floor() * 4.0).clamp(32.0, 140.0)
}

fn why_not(why: Refused) -> &'static str {
    match why {
        Refused::InCheck => "Your king would be in check.",
        _ => "That piece can't go there.",
    }
}

impl ChessScreen {
    /// Take in the newest view.
    fn hear(&mut self, view: &View) {
        if self.seen && self.game.moves() == view.moves {
            return;
        }
        let had = self.game.moves().len();
        let goes_on =
            self.seen && view.moves.len() >= had && view.moves[..had] == *self.game.moves();
        let Some(game) = Game::from_moves(&view.moves) else {
            return;
        };
        let mut words = Vec::with_capacity(view.moves.len());
        let mut position = *game.start_position();
        for &m in &view.moves {
            words.push(san(&position, m));
            position = position.after(m);
        }
        (self.game, self.words) = (game, words);
        if self.seen {
            (self.selected, self.promoting) = (None, None);
        }
        self.refused = None;
        self.asking_resign = false;
        self.pending = None;
        self.dragging = false;
        if !goes_on {
            // Just opened: show it as it stands.
            self.shown = view.moves.len() - usize::from(self.held).min(view.moves.len());
            self.captured.clear();
            (self.offered, self.asked_later) = (None, None);
            self.check = 1.0;
            self.end = if view.end.is_some() { 1.0 } else { 0.0 };
            self.takes = 0.0;
        }
        self.seen = true;
    }

    /// Jump to the end of whatever is moving.
    fn skip(&mut self) {
        if self.shown < self.game.moves().len() {
            self.arrive(self.game.moves().len());
        }
        self.held = false;
        self.check = 1.0;
        if self.end > 0.0 {
            self.end = 1.0;
        }
    }

    fn arrive(&mut self, shown: usize) {
        self.shown = shown;
        self.progress = 0.0;
        self.takes = 0.0;
        let position = self.game.at_ply(shown);
        if position.in_check(position.turn()) {
            self.check = 0.0;
        }
    }

    /// How long the move at `ply` is shown.
    fn length(&mut self, ply: usize, hurried: bool) -> f32 {
        let before = self.game.at_ply(ply);
        let Some(&m) = self.game.moves().get(ply) else {
            return 0.0;
        };
        let Some(piece) = before.at(m.from) else {
            return 0.0;
        };
        if board::taken_by(&before, m).is_some() {
            let first = !self.captured.contains(&piece.kind);
            self.captured.push(piece.kind);
            return match () {
                _ if hurried => HURRIED,
                _ if first => FIRST_CAPTURE,
                _ => CAPTURE,
            };
        }
        if self.dropped.take() == Some(m) && m.promo.is_none() {
            return 0.0;
        }
        if m.promo.is_some() || board::castling(piece, m).is_some() {
            SPECIAL
        } else {
            SLIDE
        }
    }

    /// Move the pictures on by a frame. `true`: something still moves.
    fn advance(&mut self, dt: f32, ended: bool, moves: bool, hurried: bool) -> bool {
        if self.held {
            return false;
        }
        let total = self.game.moves().len();
        // Never more than one move behind the one moving.
        if total > self.shown + 2 {
            self.arrive(total - 1);
        }
        if self.shown < total {
            if !moves {
                self.arrive(total);
            } else {
                if self.takes <= 0.0 {
                    self.takes = self.length(self.shown, hurried);
                    self.progress = 0.0;
                }
                self.progress += if self.takes > 0.0 {
                    dt / self.takes
                } else {
                    1.0
                };
                if self.progress >= 1.0 {
                    self.arrive(self.shown + 1);
                }
                return true;
            }
        }
        let mut busy = false;
        if self.check < 1.0 {
            self.check += dt / SHIVER;
            busy = true;
        }
        if ended && self.end < 1.0 {
            self.end = if moves {
                (self.end + dt / END_SCENE).min(1.0)
            } else {
                1.0
            };
            busy = true;
        }
        busy
    }

    /// The player may move now.
    fn my_turn(&self, view: &View, your: Option<usize>) -> bool {
        view.end.is_none() && your.is_some_and(|s| side_of(view, s) == self.game.position().turn())
    }

    /// A square pressed or a piece dropped on it.
    fn act(&mut self, at: Square) -> Option<Play> {
        self.pending = None;
        match board::tap(&self.game, self.selected, at) {
            Tap::Select(s) => {
                (self.selected, self.refused) = (Some(s), None);
                None
            }
            Tap::Clear => {
                (self.selected, self.refused) = (None, None);
                None
            }
            Tap::Move(m) => {
                (self.selected, self.refused) = (None, None);
                Some(Play::Move(m))
            }
            Tap::Promote(from, to) => {
                self.promoting = Some((from, to));
                None
            }
            Tap::Refuse(why) => {
                (self.selected, self.refused) = (None, Some(why_not(why)));
                None
            }
            Tap::Nothing => None,
        }
    }

    /// The board and what the player does on it.
    fn board(&mut self, ui: &mut egui::Ui, table: &Seated, view: &View, set: Set) -> Option<Play> {
        let side = set.square * 8.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let flip = table.your.is_some_and(|s| side_of(view, s) == Side::Black);
        let geo = Geometry {
            rect,
            square: set.square,
            flip,
        };
        let mine = self.my_turn(view, table.your);
        let mut play = None;
        let id = ui.scope_id().with("chess-square");
        let pointer = ui.input(|i| i.pointer.interact_pos());

        for sq in Square::all() {
            let response = ui.interact(
                geo.rect_of(sq),
                id.with(sq.index()),
                Sense::click_and_drag(),
            );
            let piece = self.game.position().at(sq);
            let name = match piece {
                Some(p) => format!("{sq}, {} {}", side_name(p.side), kind_name(p.kind)),
                None => format!("{sq}, empty"),
            };
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if !mine || self.promoting.is_some() {
                continue;
            }
            let own = piece.is_some_and(|p| p.side == self.game.position().turn());
            if own
                || self.selected.is_some_and(|from| {
                    board::moves_from(&self.game, from)
                        .iter()
                        .any(|m| m.to == sq)
                })
            {
                response.clone().on_hover_cursor(CursorIcon::PointingHand);
            }
            if response.drag_started() && own {
                (self.selected, self.dragging, self.refused) = (Some(sq), true, None);
            }
            if response.clicked() {
                play = self.act(sq);
            }
        }

        // Let go of a dragged piece.
        if self.dragging && !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
            if let Some(to) = pointer.and_then(|p| geo.square_at(p)) {
                // Back where it was: still picked up, for a second click.
                if self.selected != Some(to) {
                    play = self.act(to);
                    if let Some(Play::Move(m)) = play {
                        self.dropped = Some(m);
                    }
                }
            } else {
                self.selected = None;
            }
        }

        let drag = self
            .dragging
            .then_some(self.selected)
            .flatten()
            .zip(pointer);
        let moving = (self.shown < self.game.moves().len())
            .then(|| (self.shown, self.progress.clamp(0.0, 1.0)));
        let scene = Scene {
            game: &self.game,
            set,
            geo,
            moving,
            selected: self.selected.filter(|_| mine),
            hint: view.hint.filter(|_| mine),
            drag,
            check: self.check,
            end: view.end.map(|e| (e, self.end)),
        };
        let painter = ui.painter_at(rect);
        board::paint(&painter, &scene);

        if let Some((from, to)) = self.promoting {
            let cells = board::picker(&geo, to);
            let turn = self.game.position().turn();
            let mut hovered = None;
            for (i, (cell, kind)) in cells.into_iter().zip(Kind::PROMOTIONS).enumerate() {
                let response = ui
                    .interact(cell, id.with(("promote", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let name = format!("Make it a {}", kind_name(kind));
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                if response.hovered() {
                    hovered = Some(i);
                }
                if response.clicked() {
                    play = Some(Play::Move(Move {
                        from,
                        to,
                        promo: Some(kind),
                    }));
                }
            }
            board::paint_picker(&painter, &set, turn, cells, rect, hovered);
            let clicked_off = ui.input(|i| i.pointer.primary_clicked())
                && pointer.is_some_and(|p| !cells.iter().any(|c| c.contains(p)));
            if clicked_off || play.is_some() {
                (self.promoting, self.selected) = (None, None);
            }
        }
        play
    }

    /// A player's name, side, what they have taken and their clock.
    fn plate(&self, ui: &mut egui::Ui, table: &Seated, view: &View, side: Side) {
        let seat = seat_of(view, side);
        let turn = view.end.is_none() && self.game.position().turn() == side;
        ui.horizontal(|ui| {
            let name = name_of(view, table.seats, seat);
            let color = if turn {
                kit::accent()
            } else {
                kit::pal::warm_white()
            };
            // The rank before a friend's buddy's own name, where the whole row still fits.
            let mark = buddy_rank(view, table.seats, seat).map(|(branch, standing)| {
                levels::rank_mark(ui.painter(), branch, standing, text_strong(16.0), color)
            });
            let whole = |words: &str, font| {
                ui.painter()
                    .layout_no_wrap(words.to_owned(), font, color)
                    .size()
                    .x
            };
            let rest = whole(&name, text_strong(16.0))
                + whole(side_name(side), mono(11.0))
                + whole("Check", text_strong(13.0))
                + 3.0 * ui.spacing().item_spacing.x;
            if let Some(mark) = mark.filter(|m| m.width() + rest <= ui.available_width()) {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(mark.width() - ui.spacing().item_spacing.x, 20.0),
                    Sense::hover(),
                );
                let bar = mark.paint(ui.painter(), rect.left_center());
                levels::classified_hover(ui, bar);
            }
            ui.add(
                egui::Label::new(RichText::new(name).font(text_strong(16.0)).color(color))
                    .truncate(),
            );
            ui.label(
                RichText::new(side_name(side))
                    .font(mono(11.0))
                    .color(kit::pal::muted()),
            );
            if turn && self.game.position().in_check(side) {
                ui.label(
                    RichText::new("Check")
                        .font(text_strong(13.0))
                        .color(kit::pal::error()),
                );
            }
        });
        if !view.untimed {
            let by_post = view.pace.by_post();
            let ms = time_left(view, &self.game, seat, now_ms());
            let line = match () {
                _ if !by_post => clock(ms, false),
                _ if turn => format!("{} left to move", clock(ms, true)),
                _ => format!("{} a move", clock(view.pace.clock().0, true)),
            };
            let color = if turn && ms < 30_000 {
                kit::pal::error()
            } else if turn {
                kit::pal::warm_white()
            } else {
                kit::pal::muted()
            };
            ui.label(
                RichText::new(line)
                    .font(mono(if by_post { 13.0 } else { 18.0 }))
                    .color(color),
            );
        }
        // What this side has taken, as plain figurines, in the usual order.
        let mut taken = self.game.taken(side);
        taken.sort_by_key(|k| k.worth() * 10 + k.index() as i32);
        let lead = self.game.lead(side);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let set = Set {
            kings: [King::Walrus, King::Walrus],
            classic: true,
            square: 20.0,
        };
        let step = if taken.is_empty() {
            0.0
        } else {
            ((rect.width() - 50.0) / taken.len() as f32).min(14.0)
        };
        for (i, &kind) in taken.iter().enumerate() {
            let foot = pos2(rect.left() + 10.0 + step * i as f32, rect.bottom());
            paint_piece(
                ui.painter(),
                &set,
                Piece {
                    side: side.other(),
                    kind,
                },
                foot,
                Moment::Stand,
            );
        }
        if lead > 0 {
            let x = rect.left()
                + if taken.is_empty() {
                    0.0
                } else {
                    22.0 + step * (taken.len() - 1) as f32
                };
            ui.painter().text(
                pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("+{lead}"),
                mono(12.0),
                kit::pal::muted(),
            );
        }
        let words: Vec<&str> = taken.iter().map(|&k| kind_name(k)).collect();
        let said = if words.is_empty() {
            format!("{} has taken nothing", side_name(side))
        } else {
            format!("{} has taken: {}", side_name(side), words.join(", "))
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    }

    fn move_list(&self, ui: &mut egui::Ui, height: f32) {
        egui::ScrollArea::vertical()
            .id_salt("chess-moves")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.words.is_empty() {
                    ui.label(
                        RichText::new(
                            "White moves first. Click a piece, then where it goes, or drag it.",
                        )
                        .font(text(13.0))
                        .color(kit::pal::muted()),
                    );
                }
                for (i, pair) in self.words.chunks(2).enumerate() {
                    let line = format!(
                        "{:>3}. {:<8}{}",
                        i + 1,
                        pair[0],
                        pair.get(1).map_or("", String::as_str)
                    );
                    ui.label(RichText::new(line).font(mono(13.0)));
                }
            });
    }

    /// Resign, the draw offers, and what to do once it is over.
    fn buttons(&mut self, ui: &mut egui::Ui, table: &Seated, view: &View) -> Option<Play> {
        let seat = table.your?;
        if view.end.is_some() {
            ui.label(
                RichText::new("Press All tables for another game.")
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            return None;
        }
        let other = name_of(view, table.seats, 1 - seat.min(1));
        let mut play = None;
        if let Some((m, warning)) = self.pending {
            ui.add(
                egui::Label::new(
                    RichText::new(worry(&self.game, m, warning))
                        .font(text_strong(14.0))
                        .color(kit::pal::amber()),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(ui, "Play it", true) {
                    (play, self.pending, self.selected) = (Some(Play::Move(m)), None, None);
                }
                if kit::small_button(ui, "Think again", true) {
                    (self.pending, self.selected) = (None, None);
                }
            });
        } else if view.offer == Some(1 - seat.min(1)) {
            ui.label(
                RichText::new(format!("{other} offers a draw."))
                    .font(text_strong(14.0))
                    .color(kit::pal::amber()),
            );
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(ui, "Accept", true) {
                    play = Some(Play::AcceptDraw);
                }
                if kit::small_button(ui, "Play on", true) {
                    play = Some(Play::DeclineDraw);
                }
            });
        } else if view.later == Some(1 - seat.min(1)) {
            let words = format!("{other} asks to carry on later: by post, 3 days a move.");
            ui.add(
                egui::Label::new(
                    RichText::new(words)
                        .font(text_strong(14.0))
                        .color(kit::pal::amber()),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(ui, "Carry on later", true) {
                    play = Some(Play::AcceptLater);
                }
                if kit::small_button(ui, "Play on", true) {
                    play = Some(Play::DeclineLater);
                }
            });
        } else if self.asking_resign {
            ui.label(
                RichText::new("Resign this game?")
                    .font(text_strong(14.0))
                    .color(kit::pal::amber()),
            );
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(ui, "Yes, resign", true) {
                    (play, self.asking_resign) = (Some(Play::Resign), false);
                }
                if kit::small_button(ui, "Play on", true) {
                    self.asking_resign = false;
                }
            });
        } else {
            // One offer for each move of one's own: again after a move by
            // both. The "no" stays up until the move after that.
            let since = self
                .offered
                .map(|at| self.game.moves().len().saturating_sub(at));
            let asked = since.is_some_and(|n| n < 2);
            // Between friends playing live, for fun.
            let can_wait = !view.untimed
                && !view.pot
                && !view.pace.by_post()
                && table.seats.get(1 - seat.min(1)).is_some_and(|f| !f.buddy);
            let waited = self
                .asked_later
                .is_some_and(|at| self.game.moves().len().saturating_sub(at) < 2);
            let said = match () {
                _ if view.later == Some(seat) => "You asked to carry on later.".to_owned(),
                _ if view.offer == Some(seat) => "You offered a draw.".to_owned(),
                _ if since.is_some_and(|n| n <= 2) => format!("{other} wants to play on."),
                _ => String::new(),
            };
            ui.label(
                RichText::new(said)
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(ui, "Resign", true) {
                    self.asking_resign = true;
                }
                if kit::small_button(ui, "Offer a draw", view.offer.is_none() && !asked) {
                    (play, self.offered) = (Some(Play::OfferDraw), Some(self.game.moves().len()));
                }
                if can_wait
                    && kit::small_button(ui, "Carry on later", view.later.is_none() && !waited)
                {
                    (play, self.asked_later) =
                        (Some(Play::OfferLater), Some(self.game.moves().len()));
                }
            });
        }
        play
    }

    /// Take back, the buddy's hint, and the two switches.
    fn helpers(&mut self, ui: &mut egui::Ui, table: &Seated, view: &View) -> Option<Play> {
        let seat = table.your?;
        let mut play = None;
        if view.end.is_none() {
            let moved = self.game.moves().len() > usize::from(side_of(view, seat) == Side::Black);
            ui.horizontal_wrapped(|ui| {
                if kit::small_button(
                    ui,
                    &format!("Take back ({})", view.backs_left),
                    view.backs_left > 0 && moved,
                ) {
                    play = Some(Play::TakeBack);
                }
                let may =
                    view.hints_left > 0 && view.hint.is_none() && self.my_turn(view, table.your);
                if kit::small_button(
                    ui,
                    &format!("What would you do? ({})", view.hints_left),
                    may,
                ) {
                    play = Some(Play::Hint);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            let mut on = lookout(ui, view);
            if ui.checkbox(&mut on, "Look out for me").changed() {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("chess-lookout"), on));
                self.pending = None;
            }
            ui.checkbox(&mut self.how, "How they move");
        });
        play
    }

    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        table: &Seated,
        view: &View,
        height: f32,
    ) -> Option<Play> {
        let bottom = table.your.map_or(Side::White, |s| side_of(view, s));
        let top_of_panel = ui.cursor().top();
        self.plate(ui, table, view, bottom.other());
        kit::divider(ui);

        let line = status(view, &self.game, table.your, table.seats);
        let color = match view.end {
            Some(_) => kit::pal::amber(),
            None if self.my_turn(view, table.your) => kit::accent(),
            None => kit::pal::warm_white(),
        };
        ui.add(
            egui::Label::new(
                RichText::new(line)
                    .font(text_strong(if view.end.is_some() { 18.0 } else { 15.0 }))
                    .color(color),
            )
            .wrap(),
        );
        let last = self.game.moves().len().checked_sub(1).and_then(|i| {
            let before = self.game.at_ply(i);
            let m = self.game.moves()[i];
            board::taken_by(&before, m).filter(|t| t.0 != m.to)
        });
        let note = match () {
            _ if self.refused.is_some() => self.refused,
            _ if view.end.is_some() && !view.counts => Some("Too short to count."),
            _ if last.is_some() => Some("En passant: a pawn that has just jumped two squares can be taken as if it had moved one."),
            _ => None,
        };
        if let Some(note) = note {
            ui.add(
                egui::Label::new(
                    RichText::new(note)
                        .font(text(13.0))
                        .color(kit::pal::amber()),
                )
                .wrap(),
            );
        }
        if let Some(piece) = view
            .hint
            .filter(|_| self.my_turn(view, table.your))
            .and_then(|at| self.game.position().at(at))
        {
            let temper = table
                .your
                .and_then(|s| table.seats.get(s))
                .and_then(|f| f.dressed.as_ref())
                .map(|d| d.buddy.temper);
            ui.add(
                egui::Label::new(
                    RichText::new(pointing(temper, kind_name(piece.kind)))
                        .font(text_strong(13.0))
                        .color(kit::pal::amber()),
                )
                .wrap(),
            );
        }
        ui.add_space(space::S);

        // The list takes what the rest leaves over.
        let help = helped(view, table);
        let below = match () {
            _ if help => 262.0,
            _ if view.untimed => 148.0,
            _ => 196.0,
        };
        let list = (height - (ui.cursor().top() - top_of_panel) - below).max(40.0);
        if help && self.how {
            egui::ScrollArea::vertical()
                .id_salt("chess-how")
                .max_height(list)
                .min_scrolled_height(list)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for line in HOW {
                        ui.add(egui::Label::new(RichText::new(line).font(text(13.0))).wrap());
                    }
                });
        } else {
            self.move_list(ui, list);
        }

        kit::divider(ui);
        self.plate(ui, table, view, bottom);
        ui.add_space(space::S);
        let mut play = self.buttons(ui, table, view);
        if help {
            play = self.helpers(ui, table, view).or(play);
        }
        ui.add_space(space::S);
        let classic = egui::Id::unique("chess-classic");
        let now = ui.data(|d| d.get_temp::<bool>(classic)).unwrap_or(false);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Pieces")
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            if let Some(i) = kit::segmented(
                ui,
                ["Buddies", "Classic"],
                usize::from(now),
                [kit::accent(); 2],
                true,
            ) {
                ui.data_mut(|d| d.insert_temp(classic, i == 1));
            }
        });
        play
    }
}

impl Screen for ChessScreen {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let Ok(view) = serde_json::from_value::<View>(table.view.clone()) else {
            ui.label("This game is from a newer Banada. Update to play it.");
            return None;
        };
        self.hear(&view);
        // Any click skips what is moving, and still does what it does.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.skip();
        }
        let now = now_ms();
        let live = view.end.is_none() && !view.untimed && !view.pace.by_post();
        let hurried = live && (0..2).any(|s| time_left(&view, &self.game, s, now) < 30_000);
        // Capped, so a buddy's think does not jump a move to its end.
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        if self.advance(dt, view.end.is_some(), table.moves, hurried) {
            ui.ctx().request_repaint();
        } else if live {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }

        let room = ui.available_size();
        let square = square_for(room);
        let panel = (room.x - square * 8.0 - GAP).clamp(PANEL_MIN.min(room.x), PANEL_MAX);
        let classic = ui
            .data(|d| d.get_temp::<bool>(egui::Id::unique("chess-classic")))
            .unwrap_or(false);
        let plain = Dressed::plain(Buddy::of("chess"));
        let kings = [Side::White, Side::Black].map(|side| {
            let face = table.seats.get(seat_of(&view, side));
            match face {
                Some(f) if f.buddy && view.strength == Strength::Walrus => King::Walrus,
                Some(f) => King::Buddy(f.dressed.as_ref().unwrap_or(&plain)),
                None => King::Buddy(&plain),
            }
        });
        let set = Set {
            kings,
            classic,
            square,
        };
        let mut play = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // The board and its panel stand in the middle of the page.
            ui.add_space(
                ((room.x - square * 8.0 - GAP - panel) / 2.0)
                    .floor()
                    .max(0.0),
            );
            play = self.board(ui, table, &view, set);
            if let Some(Play::Move(m)) = play {
                let warning = (helped(&view, table) && lookout(ui, &view))
                    .then(|| warn(&self.game, m))
                    .flatten();
                if let Some(warning) = warning {
                    (play, self.dropped) = (None, None);
                    (self.pending, self.selected) = (Some((m, warning)), Some(m.from));
                }
            }
            ui.add_space(GAP);
            let height = square * 8.0;
            ui.allocate_ui_with_layout(
                vec2(panel, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(panel);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(p) = self.panel(ui, table, &view, height) {
                        play = Some(p);
                    }
                },
            );
        });
        play.and_then(|p| serde_json::to_value(p).ok())
    }

    fn options(&mut self, ui: &mut egui::Ui) -> Value {
        let choices = &mut self.choices;
        let colors = [kit::accent(); 4];
        let by = kit::fit::flowing(ui);
        let label = |ui: &mut egui::Ui, words: &str| {
            ui.add_space(space::XS * by);
            ui.label(
                RichText::new(words)
                    .font(text(13.0 * by))
                    .color(kit::pal::muted()),
            );
        };
        label(ui, "How hard buddies try");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(
                ui,
                ["Go easy", "Their own game", "Try hard", "Mr. Walrus"],
                choices.strength,
                colors,
                true,
            ) {
                choices.strength = i;
            }
        });
        label(ui, "You play");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(
                ui,
                ["Surprise me", "White", "Black"],
                choices.side,
                [kit::accent(); 3],
                true,
            ) {
                choices.side = i;
            }
        });
        label(ui, "Clock with friends (none against buddies)");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(
                ui,
                ["10 min", "5 min", "30 min", "1 day", "3 days", "7 days"],
                choices.pace,
                [kit::accent(); 6],
                true,
            ) {
                choices.pace = i;
            }
        });
        ui.add_space(space::S);
        let mut options = json!({ "strength": STRENGTHS[choices.strength.min(3)], "pace": PACES[choices.pace.min(5)] });
        if choices.side > 0 {
            options["side"] = json!(if choices.side == 1 { "white" } else { "black" });
        }
        options
    }

    fn roomy(&self) -> bool {
        true
    }
}

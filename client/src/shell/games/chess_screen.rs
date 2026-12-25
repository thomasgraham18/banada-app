//! Kings of the Ice: chess at the friends' table and against the buddies. The
//! room does the seats, saving and sending; this draws the rules' `View` and
//! hands back a `Play`.
//!
//! The page takes the whole window and follows the approved drawing: a board
//! of ice seen a little from the front (`layout`, `ice`, `board`), who plays
//! round it (`around`), the game's words and buttons at the right (`side`) and
//! two cards over it (`panels`). The room, the buddies' places and the top row
//! are the card table's (`full_table`, `tabletop`).

mod around;
mod board;
mod ice;
mod layout;
mod panels;
mod side;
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
        warn, Draw, End, Game, How, Kind, Move, Refused, Side, Square, Warning,
    },
    ranks::Branch,
};
use banada_ui::{
    feel::Blow,
    self as kit,
    buddy::Dressed,
    chess_art::{King, Set},
    space, text,
};
use eframe::egui::{self, CursorIcon, RichText, Role, Sense, WidgetInfo};
use serde_json::{json, Value};

use self::{
    board::{Scene, Tap},
    layout::Layout,
};
use super::{
    full_table as ft,
    room::screens::{Asked, Host, Screen, SeatFace, Seated},
    tabletop::{self, Stage, Top, TopRow},
};
use crate::games::save::IglooSave;

#[cfg(feature = "ui-testing")]
pub(in crate::shell) use states::{open as test_open, STATES as TEST_STATES};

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

/// "How they move": a line a piece, pawn to king.
const HOW: [&str; 6] = ["ahead; takes slantwise", "an L, and it jumps", "any way slantwise", "any way straight", "straight or slantwise", "one step. Keep it safe!"];

/// Where "Look out for me" and the choice of figurines are kept while Banada
/// runs.
const LOOKOUT: &str = "chess-lookout";
const CLASSIC: &str = "chess-classic";

/// What "Look out for me" asks before `m`.
fn worry(game: &Game, m: Move, warning: Warning) -> String {
    match warning {
        Warning::MateNext => "That lets them checkmate you next move. Play it anyway?".to_owned(),
        Warning::Loose(at) => {
            let kind = game.position().after(m).at(at).map_or("piece", |p| kind_name(p.kind));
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
    ui.data(|d| d.get_temp::<bool>(egui::Id::unique(LOOKOUT))).unwrap_or(view.strength == Strength::Easy)
}

const STRENGTHS: [Strength; 4] = [Strength::Easy, Strength::Own, Strength::Hard, Strength::Walrus];
const PACES: [Pace; 6] = [Pace::Standard, Pace::Quick, Pace::Long, Pace::Day1, Pace::Day3, Pace::Day7];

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
    /// The card lying over the page.
    panel: Option<Panel>,
    /// Leaving a table for the pot is being asked about.
    asking_leave: bool,
    check: f32,
    end: f32,
    /// Who has just begun to take a piece, until the room has seen it.
    took: Option<Side>,
    /// The move whose capture has already jolted the board, and whether the
    /// mate has.
    struck: Option<usize>,
    mated: bool,
    /// Who is glad about a piece, and since when.
    cheer: Option<(Side, f64)>,
    /// Mr. Walrus's move and the bubble's pop.
    scene: ft::Scene,
}

/// A card over the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    /// Every piece and how it moves.
    How,
    More,
}

/// One frame's page: where it all is, and the game as this seat sees it.
struct Page<'a> {
    at: Layout,
    /// The same page for what is borrowed from the card table.
    places: ft::Places,
    table: &'a Seated<'a>,
    view: &'a View,
    game: &'a Game,
    host: &'a Host<'a>,
    /// The side at the front.
    bottom: Side,
}

impl Default for ChessScreen {
    fn default() -> Self {
        ChessScreen {
            // "Their own game", and a surprise for the side.
            choices: Choices { strength: 1, ..Default::default() },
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
            panel: None,
            asking_leave: false,
            check: 1.0,
            end: 0.0,
            took: None,
            struck: None,
            mated: false,
            cheer: None,
            scene: Default::default(),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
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
fn buddy_rank<'a>(view: &View, seats: &'a [SeatFace], seat: usize) -> Option<(Branch, &'a Standing)> {
    let face = seats.get(seat).filter(|f| f.buddy && view.strength != Strength::Walrus)?;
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
                let won = if mine == Some(by) { "You won.".to_owned() } else { format!("{} won.", name(by)) };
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
    let check = if game.position().in_check(turn) { "Check! " } else { "" };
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
        let goes_on = self.seen && view.moves.len() >= had && view.moves[..had] == *self.game.moves();
        let Some(game) = Game::from_moves(&view.moves) else { return };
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
        (self.asking_resign, self.asking_leave) = (false, false);
        self.pending = None;
        self.dragging = false;
        if !goes_on {
            (self.took, self.cheer, self.panel) = (None, None, None);
            (self.struck, self.mated) = (None, false);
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
        let Some(&m) = self.game.moves().get(ply) else { return 0.0 };
        let Some(piece) = before.at(m.from) else { return 0.0 };
        if board::taken_by(&before, m).is_some() {
            self.took = Some(piece.side);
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
                self.progress += if self.takes > 0.0 { dt / self.takes } else { 1.0 };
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
            self.end = if moves { (self.end + dt / END_SCENE).min(1.0) } else { 1.0 };
            busy = true;
        }
        busy
    }

    /// A capture jolts the board as the piece lands, harder for a bigger one,
    /// and so does a mate.
    fn blows(&mut self, view: &View, set: &Set) {
        let moving = self.shown < self.game.moves().len();
        if moving && self.struck != Some(self.shown) {
            let before = self.game.at_ply(self.shown);
            let Some(&m) = self.game.moves().get(self.shown) else { return };
            let taken = board::taken_by(&before, m).zip(before.at(m.from));
            if let Some(((_, taken), piece)) = taken {
                if self.progress >= banada_ui::chess_art::capture_hit(set, piece) {
                    self.struck = Some(self.shown);
                    self.scene.blow(
                        0.0,
                        match taken.kind {
                            Kind::Pawn => Blow::Tap,
                            Kind::Queen => Blow::Heavy,
                            _ => Blow::Capture,
                        },
                    );
                }
            }
        }
        // Only a mate that happens in front of the player: a finished game
        // taken up again has its end scene played out already.
        let mate = matches!(view.end, Some(End::Won { how: How::Checkmate, .. }));
        if mate && !self.mated && !moving && self.end > 0.0 && self.end < 0.2 {
            self.mated = true;
            self.scene.blow(0.0, Blow::BigWin);
        }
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
    fn board(&mut self, ui: &mut egui::Ui, page: &Page, set: Set) -> Option<Play> {
        let (at, view, table) = (page.at, page.view, page.table);
        let mine = self.my_turn(view, table.your) && self.panel.is_none();
        let mut play = None;
        let mut hovered = None;
        let id = ui.scope_id().with("chess-square");
        let pointer = ui.input(|i| i.pointer.interact_pos());
        // The squares' rectangles overlap a little, the board being seen at a
        // slant: the pointer says which one is meant.
        let under = |response: &egui::Response, sq: Square, p: Option<egui::Pos2>| p.filter(|p| response.rect.contains(*p)).and_then(|p| at.square_at(p)).unwrap_or(sq);

        for sq in Square::all() {
            let response = ui.interact(at.bounds(sq), id.with(sq.index()), Sense::click_and_drag());
            let piece = self.game.position().at(sq);
            let name = match piece {
                Some(p) => format!("{sq}, {} {}", side_name(p.side), kind_name(p.kind)),
                None => format!("{sq}, empty"),
            };
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if !mine || self.promoting.is_some() {
                continue;
            }
            let own = |s: Square| self.game.position().at(s).is_some_and(|p| p.side == self.game.position().turn());
            if response.hovered() || response.has_focus() {
                let on = under(&response, sq, ui.input(|i| i.pointer.hover_pos()));
                let goes = self.selected.is_some_and(|from| board::moves_from(&self.game, from).iter().any(|m| m.to == on));
                if own(on) || goes {
                    hovered = Some(on);
                    response.clone().on_hover_cursor(CursorIcon::PointingHand);
                }
            }
            if response.drag_started() {
                let from = under(&response, sq, ui.input(|i| i.pointer.press_origin()));
                if own(from) {
                    (self.selected, self.dragging, self.refused) = (Some(from), true, None);
                }
            }
            if response.clicked() {
                play = self.act(under(&response, sq, response.interact_pointer_pos()));
            }
        }

        // Let go of a dragged piece.
        if self.dragging && !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
            if let Some(to) = pointer.and_then(|p| at.square_at(p)) {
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

        let drag = self.dragging.then_some(self.selected).flatten().zip(pointer);
        let moving = (self.shown < self.game.moves().len()).then(|| (self.shown, self.progress.clamp(0.0, 1.0)));
        let scene = Scene {
            game: &self.game,
            set,
            at,
            moving,
            selected: self.selected.filter(|_| self.my_turn(view, table.your)),
            hint: view.hint.filter(|_| self.my_turn(view, table.your)),
            hovered,
            drag,
            check: self.check,
            end: view.end.map(|e| (e, self.end)),
        };
        let painter = ui.painter();
        scene.marks(painter);
        scene.pieces(painter);

        if let Some((from, to)) = self.promoting {
            let cells = board::picker(&at, to);
            let turn = self.game.position().turn();
            let over = |p: Option<egui::Pos2>| p.and_then(|p| at.square_at(p)).and_then(|s| cells.iter().position(|c| *c == s));
            let mut chosen = None;
            for (i, (cell, kind)) in cells.into_iter().zip(Kind::PROMOTIONS).enumerate() {
                let response = ui.interact(at.bounds(cell), id.with(("promote", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let name = format!("Make it a {}", kind_name(kind));
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                if response.clicked() {
                    let on = over(response.interact_pointer_pos().filter(|p| response.rect.contains(*p)));
                    chosen = Some(on.map_or(kind, |i| Kind::PROMOTIONS[i]));
                }
            }
            scene.picking(ui.painter(), turn, cells, over(ui.input(|i| i.pointer.hover_pos())));
            play = chosen.map(|kind| Play::Move(Move { from, to, promo: Some(kind) }));
            let clicked_off = ui.input(|i| i.pointer.primary_clicked()) && over(pointer).is_none();
            if clicked_off || play.is_some() {
                (self.promoting, self.selected) = (None, None);
            }
        }
        play
    }

    /// Who plays for each side's king.
    fn pieces<'a>(&self, ui: &egui::Ui, view: &View, seats: &'a [SeatFace], plain: &'a Dressed, square: f32) -> Set<'a> {
        let classic = ui.data(|d| d.get_temp::<bool>(egui::Id::unique(CLASSIC))).unwrap_or(false);
        let kings = [Side::White, Side::Black].map(|side| match seats.get(seat_of(view, side)) {
            Some(f) if f.buddy && view.strength == Strength::Walrus => King::Walrus,
            Some(f) => King::Buddy(f.dressed.as_ref().unwrap_or(plain)),
            None => King::Buddy(plain),
        });
        Set { kings, classic, square, grow: 1.0 }
    }

    /// The whole page, top row and all.
    fn page(&mut self, ui: &mut egui::Ui, table: &Seated, view: &View, host: &Host) -> (Option<Play>, Option<Asked>) {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let bottom = table.your.map_or(Side::White, |s| side_of(view, s));
        let at = Layout::new(rect, bottom == Side::Black);
        // The card table's night wall and doorway, to this drawing's measures.
        let places = ft::Places {
            s: at.s,
            small: at.small,
            vw: at.vw,
            vh: at.vh,
            cx: at.cx,
            yb: at.sill(),
            arch: at.arch,
            arch_h: at.arch_h,
            wal: at.pick(0.45, 0.275),
            ..ft::Places::new(rect)
        };
        let game = self.game.clone();
        let page = Page { at, places, table, view, game: &game, host, bottom };
        let now = ui.input(|i| i.time);
        self.scene.begin(now, table.moves, &[1; 3]);
        let walrus = view.strength == Strength::Walrus;
        if let Some(taker) = self.took.take() {
            self.cheer = Some((taker, now));
            if walrus {
                self.scene.play(if taker == bottom { ft::Clip::Groan } else { ft::Clip::Pleased });
            }
        }
        ft::ice::wall(ui.painter(), &places);
        self.scene.mark(ui.painter());
        if walrus {
            self.scene.walrus(ui.painter(), &places);
            Self::walrus_named(ui, &page);
        }
        ice::paint(ui.painter(), &at, &places);
        self.across(ui, &page);

        let plain = Dressed::plain(Buddy::of("chess"));
        let set = self.pieces(ui, view, table.seats, &plain, 0.0);
        let mut play = self.board(ui, &page, set);
        self.blows(view, &set);
        if let Some(Play::Move(m)) = play {
            let warning = (helped(view, table) && lookout(ui, view)).then(|| warn(&self.game, m)).flatten();
            if let Some(warning) = warning {
                (play, self.dropped) = (None, None);
                (self.pending, self.selected) = (Some((m, warning)), Some(m.from));
            }
        }
        self.mine(ui, &page);
        self.names(ui, &page, &set);
        self.bubble(ui, &page);
        let (pressed, mut asked) = self.column(ui, &page);
        play = pressed.or(play);

        self.scene.jolt(ui);
        let row = TopRow { title: "Kings of the Ice", modes: &[], chosen: 0, right: Some("Rules"), also: &[], extra: None, save: host.save, note: None, short: false, book: None };
        if tabletop::top_row_bare(ui, &Stage::new(ui.ctx(), rect), &row, table.moves) == Some(Top::Right) {
            self.panel = Some(Panel::How);
        }
        let (pressed, wanted) = self.card(ui, &page, &set);
        play = pressed.or(play);
        asked = wanted.or(asked);
        self.scene.finish(ui, &places, &|n| n.to_string());
        (play, asked)
    }
}

impl Screen for ChessScreen {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        // Without a room round it (tests): nothing to leave, and no shells.
        let save = IglooSave::default();
        let host = Host { save: &save, leave: None, again: false, copy: false, pot: Vec::new() };
        self.show_whole(ui, table, &host).0
    }

    fn whole_window(&self) -> bool {
        true
    }

    fn show_whole(&mut self, ui: &mut egui::Ui, table: &Seated, host: &Host) -> (Option<Value>, Option<Asked>) {
        let Ok(view) = serde_json::from_value::<View>(table.view.clone()) else {
            ui.label("This game is from a newer Banada. Update to play it.");
            return (None, None);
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
        // A blow holds the pieces still for a moment.
        let frozen = self.scene.frozen(ui.input(|i| i.time));
        if frozen || self.advance(dt, view.end.is_some(), table.moves, hurried) {
            ui.ctx().request_repaint();
        } else if live {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let (play, asked) = self.page(ui, table, &view, host);
        (play.and_then(|p| serde_json::to_value(p).ok()), asked)
    }

    fn options(&mut self, ui: &mut egui::Ui) -> Value {
        let choices = &mut self.choices;
        let colors = [kit::accent(); 4];
        let by = kit::fit::flowing(ui);
        let label = |ui: &mut egui::Ui, words: &str| {
            ui.add_space(space::XS * by);
            ui.label(RichText::new(words).font(text(13.0 * by)).color(kit::pal::muted()));
        };
        label(ui, "How hard buddies try");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(ui, ["Go easy", "Their own game", "Try hard", "Mr. Walrus"], choices.strength, colors, true) {
                choices.strength = i;
            }
        });
        label(ui, "You play");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(ui, ["Surprise me", "White", "Black"], choices.side, [kit::accent(); 3], true) {
                choices.side = i;
            }
        });
        label(ui, "Clock with friends (none against buddies)");
        ui.horizontal(|ui| {
            if let Some(i) = kit::segmented(ui, ["10 min", "5 min", "30 min", "1 day", "3 days", "7 days"], choices.pace, [kit::accent(); 6], true) {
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
}

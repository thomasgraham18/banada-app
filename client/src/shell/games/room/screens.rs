//! One screen per game at the shared table. A new game: a `Screen`, and its
//! line in `screen`.

use banada_core::gamenight_result::NightGame;
use banada_ui::{self as kit, buddy::Dressed};
use eframe::egui::{self, Color32};
use serde_json::Value;

use super::super::chess_screen::ChessScreen;

/// Who is in a seat, as drawn.
pub struct SeatFace {
    /// The friend's name ("You" for the player), or a buddy's own.
    pub name: String,
    pub dressed: Option<Dressed>,
    /// The buddy plays this seat.
    pub buddy: bool,
    pub away: bool,
}

/// A game in progress, as one seat sees it.
// Not every game's screen needs every field.
#[allow(dead_code)]
pub struct Seated<'a> {
    /// The rules' `View` for `your` seat (`None`: looking on).
    pub view: &'a Value,
    pub your: Option<usize>,
    /// The seats waited on.
    pub turn: &'a [usize],
    pub over: bool,
    pub winners: &'a [usize],
    pub seats: &'a [SeatFace],
    /// Until the player is moved for.
    pub left_ms: Option<u64>,
    /// Windows wants things to move.
    pub moves: bool,
}

pub trait Screen {
    /// Draw the game. Returns a move (the rules' `Move`), at any time: the
    /// rules say whether it may be made.
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value>;

    /// Choices made before a table is opened, passed to `Rules::new`.
    fn options(&mut self, _ui: &mut egui::Ui) -> Value {
        Value::Null
    }

    /// The started game takes the page: no title or menu above it.
    fn roomy(&self) -> bool {
        false
    }
}

/// How a game looks in the list.
pub struct Look {
    pub about: &'static str,
    pub color: fn() -> Color32,
}

/// `None`: this app has no screen for it, so it is not offered.
pub fn screen(game: NightGame) -> Option<(Look, Box<dyn Screen>)> {
    match game {
        NightGame::Chess => Some((Look { about: "Chess, with your buddy as king.", color: kit::accent }, Box::<ChessScreen>::default())),
        _ => None,
    }
}

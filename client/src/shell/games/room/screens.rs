//! One screen per game at the shared table. A new game: a `Screen`, and its
//! line in `screen` with a `Look` and its picture. The game room's tiles and
//! the vote come from that line; nothing else needs changing.

use banada_core::gamenight_result::NightGame;
use banada_ui::{self as kit, buddy::Dressed};
use eframe::egui::{self, Color32, Painter, Rect};
use serde_json::Value;

use super::super::pictures;
use crate::games::save::IglooSave;

mod fleet;
mod chatter;
mod dice;
mod draw;
mod four;
mod whiteout;
use super::super::chess_screen::ChessScreen;
#[cfg(feature = "ui-testing")]
pub(in crate::shell) use whiteout::{test_open as open_whiteout, TEST_STATES as WHITEOUT_STATES};

/// Who is in a seat, as drawn.
pub struct SeatFace {
    /// The friend's name ("You" for the player), or a buddy's own.
    pub name: String,
    pub dressed: Option<Dressed>,
    /// The buddy plays this seat.
    pub buddy: bool,
    /// Whose buddy that is, if a friend's.
    pub owner: Option<String>,
    pub away: bool,
    /// A friend's level, if theirs is known.
    pub standing: Option<banada_core::buddy::Standing>,
    /// How their cards look; `None`: as the player's own.
    pub cards: Option<banada_ui::decks::Look>,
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

    /// The started game takes the whole window, as Igloo 21's full table
    /// does: no menu at the left, and its own top row (`show_whole`).
    fn whole_window(&self) -> bool {
        false
    }

    /// `show` for such a game: it also draws what the room would have put
    /// round it (`host`), and says what was asked of the room.
    fn show_whole(&mut self, ui: &mut egui::Ui, table: &Seated, _host: &Host) -> (Option<Value>, Option<Asked>) {
        (self.show(ui, table), None)
    }
}

/// What the room has for a game that draws the whole window.
pub struct Host<'a> {
    /// For the purse in the top row.
    pub save: &'a IglooSave,
    /// Leaving the table, while it can be left.
    pub leave: Option<Leave>,
    /// Another game against buddies can be begun.
    pub again: bool,
    /// The game is over: its result can be copied.
    pub copy: bool,
    /// What a table for the pot says.
    pub pot: Vec<String>,
}

pub struct Leave {
    pub words: &'static str,
    /// What is asked before it, where leaving costs shells.
    pub sure: Option<String>,
}

/// What a whole-window game asks of the room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    Leave,
    Again,
    CopyResult,
}

/// How a game looks in the list.
pub struct Look {
    pub about: &'static str,
    /// What it is, in a few words, under its name on the shelf.
    pub short: &'static str,
    pub color: fn() -> Color32,
    /// A simple line drawing for its tile, fitted into the rect.
    pub picture: fn(&Painter, Rect, Color32),
}

/// `None`: this app has no screen for it, so it is not offered.
pub fn screen(game: NightGame) -> Option<(Look, Box<dyn Screen>)> {
    #[cfg(test)]
    if let Some(made_up) = super::made_up::screen(game) {
        return Some(made_up);
    }
    match game {
        NightGame::Board => Some((Look { about: "Claim the village, build igloos, catch the Walrus short-changing you.", short: "Property board game", color: kit::accent, picture: pictures::walrus_cut }, Box::new(super::super::row::Row))),
        NightGame::Igloo21 => Some((
            Look { about: "Ten rounds, everyone gets the same bet. Most ahead of the Walrus takes the pot.", short: "Blackjack, one pot", color: banada_ui::pal::cards, picture: pictures::igloo21_pot },
            Box::new(crate::shell::games::friends_table::PotTable::default()),
        )),
        NightGame::Chess => Some((Look { about: "Chess, with your buddy as king.", short: "Chess", color: kit::accent, picture: pictures::chess }, Box::<ChessScreen>::default())),
        NightGame::FourInARow => Some((Look { about: "Drop ice blocks and line up four.", short: "Four in a row", color: banada_ui::pal::cyan, picture: pictures::four_in_a_row }, Box::new(four::Icefall::default()))),
        NightGame::Fleet => Some((Look { about: "Hide creatures under the ice and drill for the other side's.", short: "Battleships", color: banada_ui::pal::violet, picture: pictures::fleet }, Box::new(fleet::Lake::default()))),
        NightGame::Cards => Some((Look { about: "Match colour or number, and empty your hand before the storm.", short: "Empty your hand first", color: banada_ui::pal::violet, picture: pictures::whiteout }, Box::<whiteout::Whiteout>::default())),
        NightGame::Dice => Some((Look { about: "Hide your dice, lie about them, call the liar.", short: "Liar\u{2019}s dice", color: banada_ui::pal::violet, picture: pictures::cold_bluff }, Box::new(dice::ColdBluff::default()))),
        NightGame::Draw => Some((Look { about: "Draw in the snow while friends guess. Made for a call.", short: "Draw and guess", color: banada_ui::pal::amber, picture: pictures::doodle }, Box::new(draw::Doodle::default()))),
        _ => None,
    }
}

/// How much bigger than drawn a board's cards, cups and buddies are, in a
/// window with room for it.
pub fn grow(ctx: &eframe::egui::Context) -> f32 {
    let window = ctx.content_rect().size();
    (window.x / 1400.0).min(window.y / 750.0).clamp(1.0, 1.6)
}

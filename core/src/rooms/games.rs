//! The games the table has. A new one: its rules in `core/src/games_*.rs`, one
//! line in `KINDS`, and a screen in the app.

use super::{igloo21::Igloo21, GameKind};
use crate::gamenight_result::NightGame;

pub static KINDS: [GameKind; 8] = [
    GameKind::of::<crate::games_board::Game>(),
    GameKind::of::<crate::games_four::Icefall>(),
    GameKind::of::<Igloo21>(),
    GameKind::of::<crate::games_fleet::Fleet>(),
    GameKind::of::<crate::games_cards::Whiteout>(),
    GameKind::of::<crate::games_dice::ColdBluff>(),
    GameKind::of::<crate::games_draw::Draw>(),
    GameKind::of::<crate::chess::table::Table>(),
];

pub fn kind(game: NightGame) -> Option<&'static GameKind> {
    KINDS.iter().find(|k| k.game == game)
}

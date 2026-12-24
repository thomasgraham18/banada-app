//! `do "chess <state>"` of the screen tests: a solo table set up in a fixed
//! position, against the first friend's buddy.

use banada_core::buddy::{Friend, Temper};
use serde_json::json;

use super::{ChessScreen, Square};
use crate::shell::games::room::GameRoom;

pub(in crate::shell) const STATES: [&str; 7] = [
    "new", "picked", "check", "promote", "capture", "won", "clocks",
];

/// The player is White in all of them.
fn moves(state: &str) -> &'static str {
    match state {
        "picked" => "e2e4 e7e5 g1f3 b8c6",
        "check" => "d2d4 e7e5 d4e5 f8b4",
        "promote" => "h2h4 g7g5 h4g5 a7a6 g5g6 a6a5 g6h7 a5a4",
        "capture" => "e2e4 d7d5 e4d5 d8d5",
        "won" => "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7",
        "clocks" => "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6",
        _ => "",
    }
}

pub(in crate::shell) fn open(room: &mut GameRoom, state: &str, friends: &[Friend]) -> bool {
    let now = super::now_ms();
    let sq = |s: &str| s.parse::<Square>().ok();
    let mut screen = ChessScreen::default();
    match state {
        "picked" => screen.selected = sq("f1"),
        "promote" => {
            screen.selected = sq("h7");
            screen.promoting = sq("h7").zip(sq("g8"));
        }
        "capture" => {
            (screen.held, screen.takes, screen.progress) = (true, 1.0, 0.45);
        }
        _ => {}
    }
    let friend = friends.first().map_or("twin-1", |f| f.key.as_str());
    let moves: Vec<&str> = moves(state).split_whitespace().collect();
    let saved = json!({
        "game": "chess",
        "seats": [{"key": "you", "buddy": null}, {"key": friend, "buddy": {"temper": Temper::Brave, "skill": 1}}],
        "state": {
            "pace": "standard", "white": 0, "moves": moves, "end": null, "offer": null,
            "offered": [null, null], "left": [543_000, 278_000], "since": now,
            "strength": "own", "untimed": state != "clocks",
        },
        "started": now,
        "ended": (state == "won").then_some(now),
        "since": now,
        "touched": now,
    });
    room.test_put(saved, Box::new(screen))
}

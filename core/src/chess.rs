//! Chess for Kings of the Ice: the rules, the notation and the buddies' engine.
//! Shared by the app (solo) and the site (the friends' table). No clock and no
//! randomness of its own.

mod board;
mod game;
mod moves;
mod notation;

pub use board::{BadText, Kind, Move, Piece, Position, Side, Square};
pub use game::{Draw, End, Game, How, Played, Refused};
pub use notation::{pgn, read_san, san};

#[cfg(test)]
mod tests {
    mod notation;
    mod rules;
}

//! Chess for Kings of the Ice: the rules, the notation and the buddies' engine.
//! Shared by the app (solo) and the site (the friends' table). No clock and no
//! randomness of its own.

mod board;
mod moves;

pub use board::{Kind, Move, Piece, Position, Side, Square};

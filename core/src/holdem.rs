//! Igloo Hold'em's rules: no-limit Texas Hold'em as a sit-and-go of two to six
//! seats, shared by the site (the friends' table) and the app (solo). No clock
//! and no randomness of its own: the caller deals a shuffled `Deck` in and
//! says when the next street comes out.
//!
//! **Never serialised:** `Hand` and `Game` hold the deck and the hole cards, so
//! they derive neither `Serialize` nor `Debug`.

mod bots;
mod deck;
mod equity;
mod game;
mod hand;
mod pots;
mod rank;
mod view;
mod wire;

use serde::{Deserialize, Serialize};

pub use crate::blackjack::Card;
pub use bots::{advice, decide, Advice, Gesture, Regular, Style, Thought, REGULARS};
pub use deck::{below, Deck, Rng, Secret};
pub use equity::{known_equity, ROLLOUTS, SAMPLES};
pub use game::{Finish, Game, Who};
pub use hand::{Hand, Legal, Move, Outcome, PotResult, Refused, Seat, Street};
pub use pots::Pot;
pub use rank::{best, words_so_far, Best, Category, Rank};
pub use view::{mine, table, HandEnd, Mine, Shown, Spot, TableView, Taken};
pub use wire::{
    parse_answer, parse_ask, Answer, Ask, Chair, Due, Emote, GameEnd, Mark, Phase, Placed, Reaction,
    ASK_TIMEOUT_SECS, HOLD_SECS, MAX_ASK_BYTES, MAX_HELD,
};

pub const SEATS: usize = 6;
/// Table chips each. They are never shells.
pub const START: u32 = 1000;
pub const HANDS_A_LEVEL: u32 = 6;
/// A late seat may be taken during hands up to this one.
pub const LATE_HANDS: u32 = 12;
/// (small, big), a level every `HANDS_A_LEVEL` hands; the last one stays.
pub const BLINDS: [(u32, u32); 8] =
    [(10, 20), (15, 30), (25, 50), (40, 80), (60, 120), (100, 200), (150, 300), (200, 400)];

/// What a game is played for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A free seat; the Walrus pays by place.
    Chips,
    /// Everyone pays this buy-in: 25, 50 or 100 only (`allowed`).
    Shells(u32),
}

impl Kind {
    pub fn allowed(self) -> bool {
        matches!(self, Kind::Chips | Kind::Shells(25 | 50 | 100))
    }
}

#[cfg(test)]
mod tests {
    mod bots;
    mod equity;
    mod game;
    mod hand;
    mod pots;
    mod rank;
    mod view;
    mod wire;
}

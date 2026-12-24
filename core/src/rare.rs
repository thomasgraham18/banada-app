//! Igloo 21's rare hands: twelve named ways to win, kept in a little book.
//! They bring no shells, ever.

use serde::{Deserialize, Serialize};

use crate::blackjack::{Card, Hand};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rare {
    ThinIce,
}

/// The rare hands of a finished round, the rarest first. `places`: the hands
/// of each of your places; `dealer`: all of his cards.
pub fn found(_places: &[&[Hand]], _dealer: &[Card]) -> Vec<Rare> {
    Vec::new()
}

//! Why a chip can't go where it was put, said in a few words on the spot.

/// What stands in the way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Why {
    /// The most that may be bet on a hand.
    Table,
    Shells,
    /// The side bet is at its most.
    SideFull,
    /// A spot was clicked with no chip picked up.
    NoChip,
    /// A side bet with no bet on the hand.
    NoHand,
    /// The first hand is the middle one.
    Middle,
}

impl Why {
    /// `table` and `side`: the most on the hands and on a side bet, as written.
    pub fn words(self, table: &str, side: &str) -> String {
        match self {
            Why::Table => format!("{table} is the most on a hand"),
            Why::Shells => "Not enough shells for that chip".to_owned(),
            Why::SideFull => format!("{side} is the most on a side bet"),
            Why::NoChip => "Pick up a chip first".to_owned(),
            Why::NoHand => "Put a bet in the circle first".to_owned(),
            Why::Middle => "The first hand is the middle one".to_owned(),
        }
    }
}

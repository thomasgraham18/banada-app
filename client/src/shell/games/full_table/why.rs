//! Why a chip can't go where it was put, said in a few words on the spot.

/// What stands in the way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Why {
    /// The most that may be bet on a hand.
    Table,
    Shells,
    /// The side bet is at its most.
    SideFull,
    /// The chip is larger than a side bet may be.
    TooBig,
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
            Why::Shells => "not enough shells".to_owned(),
            Why::SideFull => format!("{side} is the side max"),
            Why::TooBig => format!("side bets stop at {side}"),
            Why::NoHand => "bet on the hand first".to_owned(),
            Why::Middle => "bet the middle first".to_owned(),
        }
    }
}

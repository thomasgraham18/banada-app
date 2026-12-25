//! What solo's table says about money: under the moves and over a result.

use banada_core::blackjack::Table;

use super::super::*;
use crate::shell::games::full_table as ft;

/// What the cards of a solo table pay, for the words.
pub(in crate::shell::games) fn worth(money: Money, n: u64) -> String {
    money.short(u32::try_from(n).unwrap_or(u32::MAX))
}

/// What the whole table came to, in shells: hands, side bets and insurance.
/// (An old treat round counts its sardines and salmon.)
pub(in crate::shell::games) fn net_of(table: &Table) -> i64 {
    let gain = table.gain();
    // In halves, so that half a chip still tips it.
    2 * (gain.shells + gain.sardines + gain.salmon) + gain.halves
}

/// The headline: what you are up or down, and one short line only where the
/// cards don't say why.
pub(in crate::shell::games) fn head_of(table: &Table, money: Money) -> ft::labels::Head {
    use ft::labels::{Head, Tone};
    let Some(first) = table.round.as_ref() else { return Head::default() };
    let gain = table.gain();
    let net = net_of(table);
    let hands: Vec<_> = table.rounds().flat_map(|r| &r.hands).collect();
    let all = |want: Outcome| !hands.is_empty() && hands.iter().all(|h| h.outcome == Some(want));
    let amount = if (gain.shells, gain.halves) == (0, 0) { amount_of(gain, money) } else { money.change(gain) };
    if net > 0 {
        // No hand brought home more than was on it: the side bets did it.
        let beside = hands.iter().all(|h| matches!(h.outcome, Some(Outcome::Lose | Outcome::Bust | Outcome::Surrender | Outcome::Push)));
        let why = if beside { "Your side bet paid more" } else { "" };
        return Head::new(format!("You win {amount}"), why, Tone::Win);
    }
    if net == 0 {
        return Head::new(if all(Outcome::Push) { "Push" } else { "Even" }, "", Tone::Even);
    }
    let split = |r: &Round| r.hands.len() > 1;
    let beaten = rules::natural(&first.dealer) && table.rounds().any(|r| r.hands.iter().any(|h| h.total() == 21 && (split(r) || h.cards.len() > 2)));
    let title = match () {
        _ if all(Outcome::Bust) => "Bust",
        _ if all(Outcome::Surrender) => "Surrendered",
        _ => "You lose",
    };
    Head { amount, ..Head::new(title, if beaten { "His blackjack beats 21" } else { "" }, Tone::Lose) }
}

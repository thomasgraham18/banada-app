//! What both tables for several say: sums, totals and how a round went. The
//! sentences are the solo table's.

use super::*;

/// A chair's cards as a round of the rules, for its words and sums.
pub(super) fn round_of(chair: &Chair, answer: &Answer) -> Round {
    let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
    Round { stake: Stake::Shells(bet), dealer: answer.walrus.clone(), hands: chair.hands.clone(), asks: chair.asks, insured: chair.insured, sides: Vec::new(), half: chair.half }
}

/// What a bet would bring by the rules, if the hand ended so.
pub(super) fn gain_if(bet: u32, doubled: bool, outcome: Outcome) -> i64 {
    let hand = Hand { cards: Vec::new(), doubled, done: true, outcome: Some(outcome) };
    Round { stake: Stake::Shells(bet), dealer: Vec::new(), hands: vec![hand], asks: false, insured: 0, sides: Vec::new(), half: false }.gain().shells
}

/// What comes back from a hand: its own stake and what it won, by the rules.
pub(super) fn comes_back(bet: u32, hand: &Hand) -> u32 {
    let stake = i64::from(bet) * if hand.doubled { 2 } else { 1 };
    let gain = hand.outcome.map_or(0, |o| gain_if(bet, hand.doubled, o));
    u32::try_from(stake + gain).unwrap_or(0)
}

/// The side bets of a round as they were put down, by spot.
pub(super) fn side_chips(sides: &[Side]) -> [u32; 3] {
    std::array::from_fn(|i| sides.iter().find(|s| s.kind.slot() == i).map_or(0, |s| s.chips))
}

/// What a side bet pays as it may be said: before the round is over, nothing
/// that would tell the Walrus's hidden card.
pub(super) fn pays_said(side: &Side, over: bool) -> u32 {
    match side.kind {
        SideKind::Bounty if !over => side.pays.min(rules::STAR_KINGS),
        // His hand isn't all there to be seen.
        SideKind::Bust if !over => 0,
        _ => side.pays,
    }
}

/// "Pairs +200": the side bet that came in, or all of them together, and what
/// they won. The plate by the spot says which it was.
pub(super) fn side_head(sides: &[Side], over: bool, chips: &dyn Fn(u32) -> String) -> Option<(String, String)> {
    let won: Vec<_> = sides.iter().filter(|s| pays_said(s, over) > 0).collect();
    let name = match &won[..] {
        [] => return None,
        [one, rest @ ..] if rest.iter().all(|s| s.kind == one.kind) => one.kind.name(),
        _ => "Side bets",
    };
    let all = won.iter().map(|s| s.chips * pays_said(s, over)).sum();
    Some((format!("{name} +{}", chips(all)), String::new()))
}

/// The plate by a side bet's spot: the first spot that won, and a line for
/// each win there, "Any other pair" and "+200".
pub(super) fn side_plate(sides: &[Side], over: bool, chips: &dyn Fn(u32) -> String) -> Option<(usize, Vec<(String, String)>)> {
    let mut won: Vec<_> = sides.iter().filter(|s| pays_said(s, over) > 0).collect();
    won.sort_by_key(|s| s.kind.slot());
    let slot = won.first()?.kind.slot();
    Some((slot, won.iter().map(|s| (s.kind.called(pays_said(s, over)).to_owned(), format!("+{}", chips(s.chips * pays_said(s, over))))).collect()))
}

pub(super) fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

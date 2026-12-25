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

/// The headline for the best side bet that came in, and its sentence.
pub(super) fn side_head(sides: &[Side], over: bool, chips: &dyn Fn(u32) -> String) -> Option<(String, String)> {
    let best = sides.iter().max_by_key(|s| u64::from(s.chips) * u64::from(pays_said(s, over)))?;
    let pays = pays_said(best, over);
    let what = match best.kind {
        SideKind::Pairs => "Pairs".to_owned(),
        SideKind::Poker => best.kind.called(pays).to_owned(),
        SideKind::Bounty => "A 20".to_owned(),
        SideKind::Bust | SideKind::Lucky | SideKind::Match | SideKind::Suited => best.kind.called(pays).to_owned(),
    };
    (pays > 0).then(|| (format!("{} wins", best.kind.name()), format!("{what}, {pays} to 1: +{}", chips(best.chips * pays))))
}

pub(super) fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

//! What both tables for several say: sums, totals and how a round went. The
//! sentences are the solo table's.

use super::*;

/// "4/14" while an ace can be both.
pub(super) fn total_words(cards: &[Card]) -> String {
    let (total, soft) = rules::total(cards);
    if soft && total != 21 {
        format!("{}/{total}", total - 10)
    } else {
        total.to_string()
    }
}

/// A chair's cards as a round of the rules, for its words and sums.
pub(super) fn round_of(chair: &Chair, answer: &Answer) -> Round {
    let bet = if chair.bet > 0 {
        chair.bet
    } else {
        chair.past_bet
    };
    Round {
        stake: Stake::Shells(bet),
        dealer: answer.walrus.clone(),
        hands: chair.hands.clone(),
        asks: chair.asks,
        insured: chair.insured,
        sides: Vec::new(),
    }
}

/// What a bet would bring by the rules, if the hand ended so.
pub(super) fn gain_if(bet: u32, doubled: bool, outcome: Outcome) -> i64 {
    let hand = Hand {
        cards: Vec::new(),
        doubled,
        done: true,
        outcome: Some(outcome),
    };
    Round {
        stake: Stake::Shells(bet),
        dealer: Vec::new(),
        hands: vec![hand],
        asks: false,
        insured: 0,
        sides: Vec::new(),
    }
    .gain()
    .shells
}

/// What comes back from a hand: its own stake and what it won, by the rules.
pub(super) fn comes_back(bet: u32, hand: &Hand) -> u32 {
    let stake = i64::from(bet) * if hand.doubled { 2 } else { 1 };
    let gain = hand.outcome.map_or(0, |o| gain_if(bet, hand.doubled, o));
    u32::try_from(stake + gain).unwrap_or(0)
}

/// The two totals against each other, and the insurance, in a sentence each.
/// `chips`: an amount as it is written.
pub(super) fn result_lines(round: &Round, chips: &dyn Fn(u32) -> String) -> Vec<String> {
    let dealer = rules::total(&round.dealer).0;
    let mut out = Vec::new();
    match round.hands.as_slice() {
        [hand] => {
            let mine = hand.total();
            out.push(match hand.outcome {
                Some(Outcome::Win) if dealer > 21 => format!("He went over with {dealer}."),
                Some(Outcome::Win) => format!("Your {mine} beats his {dealer}."),
                Some(Outcome::Lose) if rules::natural(&round.dealer) => {
                    "His ace and ten: blackjack.".to_owned()
                }
                Some(Outcome::Lose) => format!("His {dealer} beats your {mine}."),
                Some(Outcome::Push) => format!("{mine} each."),
                Some(Outcome::Bust) => format!("Your {mine} went over 21."),
                Some(Outcome::Blackjack) if dealer > 21 => {
                    format!("Your ace and ten: blackjack. He went over with {dealer}.")
                }
                Some(Outcome::Blackjack) => format!("Your ace and ten beat his {dealer}."),
                Some(Outcome::EvenMoney) => "Paid before he looked.".to_owned(),
                Some(Outcome::Surrender) => "Half of your bet comes back.".to_owned(),
                None => return out,
            });
        }
        _ => out.push(format!("The Walrus has {dealer}.")),
    }
    if round.insured > 0 {
        let natural = rules::natural(&round.dealer);
        // What it pays, by the rules' own sums.
        let paid = Round {
            dealer: vec![Card(0), Card(9)],
            hands: Vec::new(),
            ..round.clone()
        }
        .gain()
        .shells
        .max(0) as u32;
        out.push(if natural {
            format!("Insurance paid {}.", chips(paid))
        } else {
            format!("Insurance lost {}.", chips(round.insured))
        });
    }
    out
}

/// The side bets of a round as they were put down.
pub(super) fn side_chips(sides: &[Side]) -> [u32; 3] {
    SideKind::ALL.map(|kind| sides.iter().find(|s| s.kind == kind).map_or(0, |s| s.chips))
}

/// What a side bet pays as it may be said: before the round is over, nothing
/// that would tell the Walrus's hidden card.
pub(super) fn pays_said(side: &Side, over: bool) -> u32 {
    if !over && side.kind == SideKind::Bounty {
        side.pays.min(rules::STAR_KINGS)
    } else {
        side.pays
    }
}

/// The headline for the best side bet that came in, and its sentence.
pub(super) fn side_head(
    sides: &[Side],
    over: bool,
    chips: &dyn Fn(u32) -> String,
) -> Option<(String, String)> {
    let best = sides
        .iter()
        .max_by_key(|s| u64::from(s.chips) * u64::from(pays_said(s, over)))?;
    let pays = pays_said(best, over);
    let what = match best.kind {
        SideKind::Pairs => "Pairs".to_owned(),
        SideKind::Poker => best.kind.called(pays).to_owned(),
        SideKind::Bounty => "A 20".to_owned(),
    };
    (pays > 0).then(|| {
        (
            format!("{} wins", best.kind.name()),
            format!("{what}, {pays} to 1: +{}", chips(best.chips * pays)),
        )
    })
}

pub(super) fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

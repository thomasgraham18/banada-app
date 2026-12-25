//! Your own shells as chips on your side of the felt: how many of each colour.
//! Only for show and for play: nothing here is a bet.

/// The big chip's colour, after the rack's five.
pub(in crate::shell::games) const BIG: usize = 5;
/// What each colour is worth, in chips of the table's unit, the least first.
/// The big one is worth ten of the largest.
pub(super) const WORTH: [u64; 6] = [5, 10, 25, 50, 100, 1000];
const MOST_BIG: u64 = 30;
/// Never more chips than this.
const MOST: u64 = 130;
/// A pile's height before a colour takes another.
pub(super) const TALL: u64 = 10;

/// How many chips of each colour to lay out for `chips` table units' worth of
/// shells, the big ones first. More shells are never drawn as fewer big chips.
pub(super) fn counts(chips: u64) -> Vec<(usize, u64)> {
    if chips < WORTH[0] {
        return Vec::new();
    }
    let want = MOST.min(((chips as f64).powf(1.5) / 2500.0).round() as u64);
    let mut count = [0u64; 6];
    // Enough is kept out of the big ones to be changed into every colour:
    // without it a purse just over a round number came out all the smallest.
    count[BIG] = MOST_BIG.min(chips.saturating_sub(want * 20) / WORTH[BIG]);
    let mut left = if count[BIG] == MOST_BIG { chips % WORTH[BIG] } else { chips - count[BIG] * WORTH[BIG] };
    for colour in (0..BIG).rev() {
        count[colour] = left / WORTH[colour];
        left %= WORTH[colour];
    }
    // Change chips down until there are enough, always topping up the colour
    // there is fewest of, so the spread stays mixed.
    while count.iter().sum::<u64>() < want {
        let mut order: Vec<usize> = (0..BIG).collect();
        order.sort_by_key(|&c| count[c]);
        if !order.into_iter().any(|c| feed(&mut count, c)) {
            break;
        }
    }
    (0..=BIG)
        .rev()
        .filter(|&c| count[c] > 0)
        .map(|c| (c, count[c]))
        .collect()
}

/// Poker's stack as the drawing lays it: the rack's five colours, no big one,
/// and more of them for its size, since a game's stack is small. Never more
/// than half of `most` in the largest: a small felt leaves what is over
/// undrawn (the number says it) before its piles are all one colour.
pub(super) fn poker_counts(chips: u64, most: u64) -> Vec<(usize, u64)> {
    if chips < WORTH[0] {
        return Vec::new();
    }
    let chips = chips.min(most / 2 * WORTH[BIG - 1]);
    let want = most.min((3.0 * (chips as f64).sqrt()).round() as u64);
    let mut count = [0u64; 6];
    let mut left = chips;
    for colour in (0..BIG).rev() {
        count[colour] = left / WORTH[colour];
        left %= WORTH[colour];
    }
    // Changed down, the colour there is fewest of first.
    while count.iter().sum::<u64>() < want {
        let mut order: Vec<usize> = (0..BIG).collect();
        order.sort_by_key(|&c| count[c]);
        if !order.into_iter().any(|c| feed(&mut count, c)) {
            break;
        }
    }
    (0..BIG)
        .rev()
        .filter(|&c| count[c] > 0)
        .map(|c| (c, count[c]))
        .collect()
}

/// One more of `colour`, by breaking a larger chip into it.
fn feed(count: &mut [u64; 6], colour: usize) -> bool {
    // The chip that is broken, and what it becomes.
    let (from, parts): (usize, &[(usize, u64)]) = match colour {
        0 => (1, &[(0, 2)]),
        1 => (2, &[(1, 2), (0, 1)]),
        2 => (3, &[(2, 2)]),
        3 => (4, &[(3, 2)]),
        _ => (BIG, &[(4, 10)]),
    };
    // A few big ones are always kept.
    let has = if from == BIG {
        count[BIG] >= 4
    } else {
        count[from] > 0 || feed(count, from)
    };
    if has {
        count[from] -= 1;
        for &(c, n) in parts {
            count[c] += n;
        }
    }
    has
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However the purse falls, a stack of any size is in more than two
    /// colours, and none is most of it.
    #[test]
    fn no_purse_is_cut_into_one_colour() {
        let mut found = Vec::new();
        for chips in 1_500..60_000 {
            let c = counts(chips);
            let all: u64 = c.iter().map(|c| c.1).sum();
            let most = c.iter().map(|c| c.1).max().unwrap_or(0);
            if c.len() < 3 || most * 3 > all * 2 {
                found.push(format!("{chips}: {c:?}"));
            }
        }
        assert!(found.is_empty(), "{} {:?}", found.len(), &found[..found.len().min(12)]);
    }

    #[test]
    fn the_stack_is_worth_what_you_have_in_whole_chips() {
        assert!(counts(4).is_empty());
        for chips in (5..40_000).step_by(5) {
            let c = counts(chips);
            let worth: u64 = c.iter().map(|&(colour, n)| WORTH[colour] * n).sum();
            // Past thirty big ones the rest is not drawn.
            if chips / 1000 <= MOST_BIG {
                assert_eq!(worth, chips, "{c:?}");
            }
            assert!(
                c.iter().map(|&(_, n)| n).sum::<u64>() <= MOST + 40,
                "{chips}: {c:?}"
            );
        }
    }

    #[test]
    fn pokers_stack_is_whole_and_mixed() {
        for chips in (5..=6_000).step_by(5) {
            let c = poker_counts(chips, 130);
            let worth: u64 = c.iter().map(|&(colour, n)| WORTH[colour] * n).sum();
            assert_eq!(worth, chips, "{c:?}");
        }
        let c = poker_counts(1_000, 130);
        assert!(c.len() >= 3, "{c:?}");
        assert!(c.iter().map(|&(_, n)| n).sum::<u64>() >= 90, "{c:?}");
        // Every chip of six players, on the small felt too.
        for most in [60, 130] {
            let c = poker_counts(6_000, most);
            let all: u64 = c.iter().map(|&(_, n)| n).sum();
            assert!(c.len() >= 3 && c.iter().all(|&(_, n)| n * 3 <= all * 2), "{most}: {c:?}");
        }
    }

    /// Winning never makes the stack shrink to a handful, round thousands
    /// included (#85, #92, #96).
    #[test]
    fn a_purse_over_a_round_thousand_keeps_its_stack() {
        let all = |chips| counts(chips).iter().map(|c| c.1).sum::<u64>();
        for thousand in (1..=40).map(|k| k * 1_000) {
            let (below, at, above) = (all(thousand - 5), all(thousand), all(thousand + 5));
            assert!(at + 10 >= below && above + 10 >= at, "{thousand}: {below} {at} {above}");
            assert!(at >= 15, "{thousand}: {at}");
        }
        let mut last = 0;
        for chips in (5..=60_000).step_by(5) {
            let n = all(chips);
            assert!(n + 10 >= last, "{chips}: {last} then {n}");
            last = n;
        }
    }

    #[test]
    fn a_rich_player_has_a_mixed_heap() {
        let c = counts(30_000);
        assert_eq!(c.len(), 6, "{c:?}");
        assert!(c.iter().map(|&(_, n)| n).sum::<u64>() >= MOST);
    }
}

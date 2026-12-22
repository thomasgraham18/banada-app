//! The uncalled bet, the side pots and how a pot is shared.

use super::SEATS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pot {
    pub amount: u32,
    /// Who can win it.
    pub eligible: [bool; SEATS],
}

/// Seats clockwise, starting left of the button (the button last).
pub(super) fn from_left(button: usize) -> impl Iterator<Item = usize> {
    (1..=SEATS).map(move |d| (button + d) % SEATS)
}

/// What one live seat put in beyond everybody else, and goes back to it.
pub(super) fn uncalled(committed: &[u32; SEATS], live: &[bool; SEATS]) -> Option<(usize, u32)> {
    let top = (0..SEATS).max_by_key(|&i| committed[i])?;
    let next = (0..SEATS).filter(|&i| i != top).map(|i| committed[i]).max()?;
    let extra = committed[top] - next;
    (extra > 0 && live[top]).then_some((top, extra))
}

/// The main pot, then the side pots. `levels` is how far into the pots each
/// seat still in the hand reaches (`None`: folded or not dealt in). Folded
/// chips count in the layer they reach; above the top level, in the last pot.
pub(super) fn build(committed: &[u32; SEATS], levels: &[Option<u32>; SEATS]) -> Vec<Pot> {
    let mut steps: Vec<u32> = levels.iter().flatten().copied().filter(|&l| l > 0).collect();
    steps.sort_unstable();
    steps.dedup();
    let mut pots: Vec<Pot> = Vec::new();
    let mut below = 0;
    for level in steps {
        let amount = committed.iter().map(|&c| c.min(level) - c.min(below)).sum();
        below = level;
        if amount == 0 {
            continue;
        }
        let eligible = std::array::from_fn(|i| levels[i].is_some_and(|l| l >= level));
        match pots.last_mut() {
            Some(last) if last.eligible == eligible => last.amount += amount,
            _ => pots.push(Pot { amount, eligible }),
        }
    }
    if let Some(last) = pots.last_mut() {
        last.amount += committed.iter().map(|&c| c - c.min(below)).sum::<u32>();
    }
    pots
}

/// Split evenly among the winners; odd chips go one each from the first winner
/// left of the button. `winners` must be in that order.
pub(super) fn split(amount: u32, winners: &[usize], won: &mut [u32; SEATS]) {
    let Ok(n @ 1..) = u32::try_from(winners.len()) else { return };
    for (place, &seat) in (0u32..).zip(winners) {
        won[seat] += amount / n + u32::from(place < amount % n);
    }
}

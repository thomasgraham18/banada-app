//! How good cards are, in whole thousandths. A buddy's `equity` is given only
//! what its owner can see (two cards and the board); `known_equity` is for
//! hands already turned face up.

use super::{best, Card, Rng};

/// Random finishes tried after the flop.
pub const ROLLOUTS: u32 = 200;

/// Chen's starting hand score, in half points.
fn chen(a: Card, b: Card) -> i32 {
    let value = |c: Card| if c.rank() == 1 { 14 } else { i32::from(c.rank()) };
    let (high, low) = (value(a).max(value(b)), value(a).min(value(b)));
    let points = match high {
        14 => 20,
        13 => 16,
        12 => 14,
        11 => 12,
        v => v,
    };
    let mut score = if high == low { (points * 2).max(10) } else { points };
    if a.suit() == b.suit() {
        score += 4;
    }
    if high != low {
        let gap = high - low - 1;
        score -= [0, 2, 4, 8, 10][gap.min(4) as usize];
        if gap <= 1 && high < 12 {
            score += 2;
        }
    }
    // Chen rounds half points up.
    (score + 1).div_euclid(2) * 2
}

/// The share of starting hands that are better than these two: 0 for the best.
pub fn top_share(a: Card, b: Card) -> u32 {
    let mine = chen(a, b);
    let better = (0..52u8)
        .flat_map(|i| (i + 1..52).map(move |j| (Card(i), Card(j))))
        .filter(|&(x, y)| chen(x, y) > mine)
        .count();
    better as u32 * 1000 / 1326
}

/// The share of the pot these cards win on average against `opponents` random
/// hands, the board finished at random.
pub fn equity(hole: [Card; 2], board: &[Card], opponents: usize, dice: &mut Rng) -> u32 {
    let board = &board[..board.len().min(5)];
    let mut unseen = [Card(0); 52];
    let mut n = 0;
    for card in (0..52).map(Card).filter(|c| !hole.contains(c) && !board.contains(c)) {
        unseen[n] = card;
        n += 1;
    }
    let opponents = opponents.clamp(1, 3);
    let missing = 5 - board.len();
    let drawn = missing + 2 * opponents;
    let mut won = 0;
    for _ in 0..ROLLOUTS {
        for i in 0..drawn {
            let j = i + dice.below((n - i) as u32) as usize;
            unseen.swap(i, j);
        }
        let mut seven = [Card(0); 7];
        seven[2..2 + board.len()].copy_from_slice(board);
        seven[2 + board.len()..].copy_from_slice(&unseen[..missing]);
        seven[..2].copy_from_slice(&hole);
        let mine = best(&seven).rank;
        let mut sharing = 1;
        let mut beaten = false;
        for theirs in unseen[missing..drawn].as_chunks::<2>().0 {
            seven[..2].copy_from_slice(theirs);
            let rank = best(&seven).rank;
            beaten |= rank > mine;
            sharing += u32::from(rank == mine);
        }
        if !beaten {
            won += 1000 / sharing;
        }
    }
    won / ROLLOUTS
}

/// Boards sampled before the flop by `known_equity`.
pub const SAMPLES: u32 = 3_000;

/// The share of one pot the first of these open hands wins against the others,
/// split pots shared. Every finish is counted from the flop on; before it,
/// `SAMPLES` boards from dice seeded by the cards, so it is the same each time.
pub fn known_equity(hands: &[[Card; 2]], board: &[Card]) -> u32 {
    let board = &board[..board.len().min(5)];
    let Some(&mine) = hands.first() else { return 0 };
    let dealt = |c: &Card| board.contains(c) || hands.iter().any(|h| h.contains(c));
    let mut unseen: Vec<Card> = (0..52).map(Card).filter(|c| !dealt(c)).collect();
    let mut seven = [Card(0); 7];
    seven[2..2 + board.len()].copy_from_slice(board);
    // In sixtieths of a pot: two to six can share one evenly.
    let (mut won, mut tried) = (0u64, 0u64);
    let mut finish = |rest: &[Card]| {
        seven[2 + board.len()..].copy_from_slice(rest);
        seven[..2].copy_from_slice(&mine);
        let best_of_mine = best(&seven).rank;
        let mut sharing = 1;
        tried += 1;
        for theirs in &hands[1..] {
            seven[..2].copy_from_slice(theirs);
            let rank = best(&seven).rank;
            if rank > best_of_mine {
                return;
            }
            sharing += u64::from(rank == best_of_mine);
        }
        won += 60 / sharing;
    };
    let missing = 5 - board.len();
    match missing {
        0 => finish(&[]),
        1 => unseen.iter().for_each(|&c| finish(&[c])),
        2 => {
            for (i, &a) in unseen.iter().enumerate() {
                unseen[i + 1..].iter().for_each(|&b| finish(&[a, b]));
            }
        }
        _ => {
            let seed = hands.iter().flatten().chain(board).fold(0u64, |s, c| s.wrapping_mul(53).wrapping_add(u64::from(c.0) + 1));
            let mut dice = Rng::new(seed);
            let n = unseen.len();
            for _ in 0..SAMPLES {
                for i in 0..missing {
                    let j = i + dice.below((n - i) as u32) as usize;
                    unseen.swap(i, j);
                }
                finish(&unseen[..missing]);
            }
        }
    }
    let all = tried.max(1) * 60;
    ((won * 1000 + all / 2) / all) as u32
}

/// Four to a flush, or four in a row open at both ends, with a card of one's
/// own in it and cards still to come.
pub fn draw(hole: [Card; 2], board: &[Card]) -> bool {
    if !(3..5).contains(&board.len()) {
        return false;
    }
    let all = || hole.iter().chain(board);
    let flush = hole.iter().any(|h| all().filter(|c| c.suit() == h.suit()).count() == 4);
    let bits = |cards: &mut dyn Iterator<Item = &Card>| {
        cards.fold(0u32, |bits, c| bits | 1 << (c.rank() - 1) | u32::from(c.rank() == 1) << 13)
    };
    let (held, own) = (bits(&mut all()), bits(&mut hole.iter()));
    // Four in a row from two to king: a card at either end makes five.
    let straight = (1..=9).any(|low| {
        let run = 0b1111 << low;
        held & run == run && own & run != 0
    });
    flush || straight
}

//! Which five cards are best, and what they are called. Ace is high, and low
//! only in A-2-3-4-5.

use std::cmp::Reverse;

use super::Card;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Category {
    HighCard,
    Pair,
    TwoPair,
    Trips,
    Straight,
    Flush,
    FullHouse,
    Quads,
    StraightFlush,
}

/// How good a hand is: the category, then five card values (2 to 14), four bits
/// each. Equal ranks split the pot.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rank(u32);

impl Rank {
    pub fn category(self) -> Category {
        use Category::*;
        const ALL: [Category; 9] =
            [HighCard, Pair, TwoPair, Trips, Straight, Flush, FullHouse, Quads, StraightFlush];
        ALL[(self.0 >> 20) as usize]
    }

    /// The `i`th value that decided it (0 to 4).
    fn value(self, i: u32) -> u8 {
        (self.0 >> (16 - 4 * i) & 15) as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Best {
    pub rank: Rank,
    /// The cards that make it, the ones that matter most first.
    pub five: [Card; 5],
}

impl Best {
    /// "Two pair, kings and nines"; a flush names its suit.
    pub fn words(&self) -> String {
        words(self.rank, self.five[0])
    }
}

/// The best five of five to seven cards.
pub fn best(cards: &[Card]) -> Best {
    let (rank, five) = judge(cards);
    Best { rank, five }
}

/// The hand held so far, also before there are five cards.
pub fn words_so_far(cards: &[Card]) -> String {
    let (rank, five) = judge(cards);
    words(rank, five[0])
}

fn value(card: Card) -> u8 {
    match card.rank() {
        1 => 14,
        r => r,
    }
}

/// The highest straight in cards sorted from high to low.
fn straight(cards: &[Card]) -> Option<[Card; 5]> {
    (5..=14u8).rev().find_map(|high| {
        let mut five = [Card(0); 5];
        for (slot, down) in five.iter_mut().zip(0u8..) {
            let want = match high - down {
                1 => 14,
                v => v,
            };
            *slot = *cards.iter().find(|c| value(**c) == want)?;
        }
        Some(five)
    })
}

/// Five (or fewer, if there aren't five) cards: those given first, then the
/// highest of the rest. Returns how many there are.
fn fill(first: &[Card], sorted: &[Card]) -> ([Card; 5], usize) {
    let mut five = [Card(0); 5];
    let mut len = 0;
    for &card in first.iter().chain(sorted) {
        if len < 5 && !five[..len].contains(&card) {
            five[len] = card;
            len += 1;
        }
    }
    (five, len)
}

fn rank_of(category: Category, cards: &[Card]) -> Rank {
    let mut packed = category as u32;
    for i in 0..5 {
        packed = packed << 4 | cards.get(i).map_or(0, |c| u32::from(value(*c)));
    }
    Rank(packed)
}

/// A straight is told by its highest card alone (in the wheel, the five).
fn run(category: Category, five: [Card; 5]) -> (Rank, [Card; 5]) {
    (Rank((category as u32) << 20 | u32::from(value(five[0])) << 16), five)
}

fn judge(cards: &[Card]) -> (Rank, [Card; 5]) {
    let mut held = [Card(0); 7];
    let n = cards.len().min(7);
    held[..n].copy_from_slice(&cards[..n]);
    let sorted = &mut held[..n];
    sorted.sort_unstable_by_key(|c| (Reverse(value(*c)), c.suit()));
    let sorted = &*sorted;

    let mut flush = None;
    for suit in 0..4 {
        let mut suited = [Card(0); 7];
        let mut len = 0;
        for &card in sorted.iter().filter(|c| c.suit() == suit) {
            suited[len] = card;
            len += 1;
        }
        // Seven cards hold at most one such suit.
        if len >= 5 {
            flush = Some((suited, len));
        }
    }
    if let Some(five) = flush.and_then(|(suited, len)| straight(&suited[..len])) {
        return run(Category::StraightFlush, five);
    }

    // The largest set of one value and the next, the higher value first.
    let mut sets: [&[Card]; 2] = [&[], &[]];
    for set in sorted.chunk_by(|a, b| value(*a) == value(*b)) {
        if set.len() > sets[0].len() {
            sets = [set, sets[0]];
        } else if set.len() > sets[1].len() {
            sets[1] = set;
        }
    }
    let [a, b] = sets;
    let made = |category, first: &[Card]| {
        let (five, len) = fill(first, sorted);
        (rank_of(category, &five[..len]), five)
    };

    if a.len() >= 4 {
        return made(Category::Quads, a);
    }
    if a.len() == 3 && b.len() >= 2 {
        let full = [a[0], a[1], a[2], b[0], b[1]];
        return (rank_of(Category::FullHouse, &full), full);
    }
    if let Some((suited, _)) = flush {
        let five = [suited[0], suited[1], suited[2], suited[3], suited[4]];
        return (rank_of(Category::Flush, &five), five);
    }
    if let Some(five) = straight(sorted) {
        return run(Category::Straight, five);
    }
    match (a.len(), b.len()) {
        (3, _) => made(Category::Trips, a),
        (2, 2) => made(Category::TwoPair, &[a[0], a[1], b[0], b[1]]),
        (2, _) => made(Category::Pair, a),
        _ => made(Category::HighCard, &[]),
    }
}

fn words(rank: Rank, first: Card) -> String {
    const ONE: [&str; 15] = [
        "", "", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "jack",
        "queen", "king", "ace",
    ];
    const MANY: [&str; 15] = [
        "", "", "twos", "threes", "fours", "fives", "sixes", "sevens", "eights", "nines", "tens",
        "jacks", "queens", "kings", "aces",
    ];
    let one = |i| ONE[usize::from(rank.value(i))];
    let many = |i| MANY[usize::from(rank.value(i))];
    let suit = ["snowflakes", "fish", "moons", "stars"][usize::from(first.suit() % 4)];
    match rank.category() {
        Category::HighCard => format!("High card, {}", one(0)),
        Category::Pair => format!("Pair of {}", many(0)),
        Category::TwoPair => format!("Two pair, {} and {}", many(0), many(2)),
        Category::Trips => format!("Three of a kind, {}", many(0)),
        Category::Straight => format!("Straight, {} high", one(0)),
        Category::Flush => format!("Flush, {suit}"),
        Category::FullHouse => format!("Full house, {} over {}", many(0), many(3)),
        Category::Quads => format!("Four of a kind, {}", many(0)),
        Category::StraightFlush => format!("Straight flush, {} high, {suit}", one(0)),
    }
}

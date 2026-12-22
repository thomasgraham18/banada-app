//! The calculated odds. Hold'em's are the exact counts of all seven-card hands.
//! Igloo 21's come from going through every way a round can go by the book,
//! with an endless shoe (each card as likely every time); a blackjack is
//! counted for eight decks. Eight real decks differ by a hair: the cards in
//! your hand are missing from the dealer's, so ties are rarer (8.30 in 100
//! against 8.35). Over 20 million hands that shows; dealt from an endless deck,
//! the same code lands on every number here (checked 2026-12-22).

use super::{basic, Move};

/// All ways to have seven cards of 52.
pub const HOLDEM_TOTAL: u64 = 133_784_560;
/// Of those, by `holdem::Category`; the 4,324 royal flushes are among the
/// straight flushes.
pub const HOLDEM_MADE: [u64; 9] = [23_294_460, 58_627_800, 31_433_400, 6_461_620, 6_180_020, 4_047_644, 3_473_184, 224_848, 41_584];

/// Shares of 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TwentyoneMath {
    /// Of the hands played (each hand of a split is one).
    pub won: f64,
    pub lost: f64,
    pub pushed: f64,
    pub surrendered: f64,
    /// Of rounds: dealt a blackjack, and dealt one the dealer doesn't have.
    pub naturals: f64,
    pub naturals_paid: f64,
    /// Of rounds: the dealer had to play and busted.
    pub walrus_busts: f64,
    /// The same, of the rounds in which he had to play.
    pub dealer_busts: f64,
    /// Play money back for each one staked.
    pub back: f64,
    /// Hands played to a round (more than 1 for the splits).
    pub per_round: f64,
}

/// A card's value, 1 (ace) to 10, and how likely it is.
fn cards() -> impl Iterator<Item = (u32, f64)> {
    (1..=10).map(|v| (v, if v == 10 { 4.0 } else { 1.0 } / 13.0))
}

/// The best total of cards adding to `hard`, and whether an ace is 11 in it.
fn best(hard: u32, ace: bool) -> (u32, bool) {
    let soft = ace && hard + 10 <= 21;
    (if soft { hard + 10 } else { hard }, soft)
}

/// Where the dealer ends: 17, 18, 19, 20, 21, bust.
type Ends = [f64; 6];

fn dealer(hard: u32, ace: bool) -> Ends {
    let total = best(hard, ace).0;
    let mut ends = [0.0; 6];
    if total >= 17 {
        ends[total.min(22) as usize - 17] = 1.0;
        return ends;
    }
    for (c, p) in cards() {
        let then = dealer(hard + c, ace || c == 1);
        ends.iter_mut().zip(then).for_each(|(e, t)| *e += p * t);
    }
    ends
}

/// What one or more hands are expected to come to, in stakes.
#[derive(Clone, Copy, Default)]
struct Sum {
    hands: f64,
    won: f64,
    pushed: f64,
    lost: f64,
    surrendered: f64,
    /// Part of `lost`.
    bust: f64,
    put: f64,
    back: f64,
}

impl Sum {
    fn add(&mut self, p: f64, o: Sum) {
        self.hands += p * o.hands;
        self.won += p * o.won;
        self.pushed += p * o.pushed;
        self.lost += p * o.lost;
        self.surrendered += p * o.surrendered;
        self.bust += p * o.bust;
        self.put += p * o.put;
        self.back += p * o.back;
    }
}

/// The table once the dealer is known to have no blackjack.
struct Facing {
    up: u32,
    ends: Ends,
    /// `play`, remembered by (hard, ace, two cards, after a split).
    known: [Option<Sum>; 22 * 8],
}

impl Facing {
    fn new(up: u32) -> Facing {
        // Under an ace there is no ten, under a ten no ace.
        let under = |c: u32| !(up == 1 && c == 10 || up == 10 && c == 1);
        let all: f64 = cards().filter(|(c, _)| under(*c)).map(|(_, p)| p).sum();
        let mut ends = [0.0; 6];
        for (c, p) in cards().filter(|(c, _)| under(*c)) {
            let then = dealer(up + c, up == 1 || c == 1);
            ends.iter_mut().zip(then).for_each(|(e, t)| *e += p / all * t);
        }
        Facing { up, ends, known: [None; 22 * 8] }
    }

    fn stand(&self, total: u32, stakes: f64) -> Sum {
        let mut s = Sum { hands: 1.0, put: stakes, ..Sum::default() };
        if total > 21 {
            (s.lost, s.bust) = (1.0, 1.0);
            return s;
        }
        for (i, p) in self.ends.iter().enumerate() {
            let theirs = 17 + i as u32;
            if theirs > 21 || total > theirs {
                s.won += p;
                s.back += p * 2.0 * stakes;
            } else if total == theirs {
                s.pushed += p;
                s.back += p * stakes;
            } else {
                s.lost += p;
            }
        }
        s
    }

    /// One hand that can't be split (any more), played by the book.
    fn play(&mut self, hard: u32, ace: bool, two: bool, split: bool) -> Sum {
        let (total, soft) = best(hard, ace);
        if total >= 21 {
            return self.stand(total, 1.0);
        }
        let at = hard as usize * 8 + usize::from(ace) * 4 + usize::from(two) * 2 + usize::from(split);
        if let Some(known) = self.known[at] {
            return known;
        }
        let sum = match basic(total, soft, None, self.up, two, false, two && !split) {
            Move::Surrender => Sum { hands: 1.0, surrendered: 1.0, put: 1.0, back: 0.5, ..Sum::default() },
            Move::Double => {
                let mut sum = Sum::default();
                for (c, p) in cards() {
                    sum.add(p, self.stand(best(hard + c, ace || c == 1).0, 2.0));
                }
                sum
            }
            Move::Hit => {
                let mut sum = Sum::default();
                for (c, p) in cards() {
                    let then = self.play(hard + c, ace || c == 1, false, split);
                    sum.add(p, then);
                }
                sum
            }
            _ => self.stand(total, 1.0),
        };
        self.known[at] = Some(sum);
        sum
    }

    /// The book splits a pair of `v` here.
    fn splits(&self, v: u32) -> bool {
        let (total, soft) = best(2 * v, v == 1);
        basic(total, soft, Some(v), self.up, true, true, true) == Move::Split
    }

    /// `waiting` hands of a split pair of `v`, each still to get its second
    /// card, with `hands` hands on the table: what they come to, and how likely
    /// every one of them busts.
    fn split(&mut self, v: u32, waiting: u32, hands: u32) -> (Sum, f64) {
        if waiting == 0 {
            return (Sum::default(), 1.0);
        }
        let (mut sum, mut bust) = (Sum::default(), 0.0);
        for (c, p) in cards() {
            // Split aces get one card each, and no more.
            if v == 1 {
                let (rest, all) = self.split(v, waiting - 1, hands);
                let one = self.stand(best(v + c, true).0, 1.0);
                sum.add(p, one);
                sum.add(p, rest);
                bust += p * one.bust * all;
            } else if c == v && hands < crate::blackjack::MAX_HANDS as u32 && self.splits(v) {
                let (rest, all) = self.split(v, waiting + 1, hands + 1);
                sum.add(p, rest);
                bust += p * all;
            } else {
                let one = self.play(v + c, c == 1, true, true);
                let (rest, all) = self.split(v, waiting - 1, hands);
                sum.add(p, one);
                sum.add(p, rest);
                bust += p * one.bust * all;
            }
        }
        (sum, bust)
    }
}

pub fn twentyone_math() -> TwentyoneMath {
    let mut all = Sum::default();
    let (mut walrus_busts, mut walrus_plays, mut natural, mut paid) = (0.0, 0.0, 0.0, 0.0);
    for (up, p_up) in cards() {
        // How likely the card under it makes a blackjack.
        let theirs = match up {
            1 => 4.0 / 13.0,
            10 => 1.0 / 13.0,
            _ => 0.0,
        };
        let mut facing = Facing::new(up);
        for (a, pa) in cards() {
            for (b, pb) in cards() {
                let p = p_up * pa * pb;
                if (a, b) == (1, 10) || (a, b) == (10, 1) {
                    natural += p;
                    paid += p * (1.0 - theirs);
                    all.add(p * theirs, Sum { hands: 1.0, pushed: 1.0, put: 1.0, back: 1.0, ..Sum::default() });
                    all.add(p * (1.0 - theirs), Sum { hands: 1.0, won: 1.0, put: 1.0, back: 2.5, ..Sum::default() });
                    continue;
                }
                all.add(p * theirs, Sum { hands: 1.0, lost: 1.0, put: 1.0, ..Sum::default() });
                let p = p * (1.0 - theirs);
                // How likely the dealer has a hand left to beat.
                let faced = if a == b && facing.splits(a) {
                    let (sum, bust) = facing.split(a, 2, 2);
                    all.add(p, sum);
                    1.0 - bust
                } else {
                    let sum = facing.play(a + b, a == 1 || b == 1, true, false);
                    all.add(p, sum);
                    1.0 - sum.bust - sum.surrendered
                };
                walrus_plays += p * faced;
                walrus_busts += p * faced * facing.ends[5];
            }
        }
    }
    // Eight decks: an ace and a ten, in either order.
    let naturals = 2.0 * 32.0 * 128.0 / (416.0 * 415.0);
    TwentyoneMath {
        won: all.won / all.hands,
        lost: all.lost / all.hands,
        pushed: all.pushed / all.hands,
        surrendered: all.surrendered / all.hands,
        naturals,
        naturals_paid: naturals * paid / natural,
        walrus_busts,
        dealer_busts: walrus_busts / walrus_plays,
        back: all.back / all.put,
        per_round: all.hands,
    }
}

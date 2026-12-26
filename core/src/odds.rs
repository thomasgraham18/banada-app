//! "Fair games": the real odds of Igloo 21 and Hold'em, worked out (`*_math`)
//! and played out (`twentyone`, `holdem`) with the games' own dealing code.
//! The simulators hold play money in memory only: they know nothing of the
//! igloo, its shells or its counters. One start number gives the same cards
//! every time.

use crate::{
    blackjack::{self, Bank, Outcome, Stake, Table},
    holdem::{best, Card, Deck, Rng},
    plinko::{self, PAYS, ROWS},
};

mod math;
pub use math::{twentyone_math, TwentyoneMath, HOLDEM_MADE, HOLDEM_TOTAL};

/// The play money on every round; 3 to 2 and surrender pay it out whole.
const BET: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Hit,
    Stand,
    Double,
    Split,
    Surrender,
}

/// By the book: the best move for the cards of the hand in play against the
/// Walrus's open card, by the known odds. It is given that card only, never his
/// hidden one. `can_*`: what the table allows right now; a move it doesn't is
/// replaced by the next best. The book says no thanks to insurance and even
/// money. The app's line over the hand and the simulators both play by this.
pub fn by_the_book(cards: &[blackjack::Card], open: blackjack::Card, can_double: bool, can_split: bool, can_surrender: bool) -> Move {
    let (total, soft) = blackjack::total(cards);
    let pair = match cards {
        [a, b] if a.value() == b.value() => Some(a.value()),
        _ => None,
    };
    basic(total, soft, pair, open.value(), can_double, can_split, can_surrender)
}

/// Basic strategy for this table: eight decks, the dealer stands on every 17
/// and looks for a blackjack first, double after a split, late surrender.
/// `pair`: the value of a pair; `up`: the dealer's open card, 1 (ace) to 10.
fn basic(total: u32, soft: bool, pair: Option<u32>, up: u32, can_double: bool, can_split: bool, can_surrender: bool) -> Move {
    // The ace counts as the highest card to beat.
    let up = if up == 1 { 11 } else { up };
    let hard = !soft;
    // Two eights are split rather than given up, where they can be.
    let eights = pair == Some(8) && can_split;
    if can_surrender && hard && !eights && (total == 16 && up >= 9 || total == 15 && up == 10) {
        return Move::Surrender;
    }
    if let Some(v) = pair.filter(|_| can_split) {
        let split = match v {
            1 | 8 => true,
            9 => up <= 9 && up != 7,
            7 | 3 | 2 => up <= 7,
            6 => up <= 6,
            4 => up == 5 || up == 6,
            _ => false,
        };
        if split {
            return Move::Split;
        }
    }
    let double = |when: bool, or: Move| if when && can_double { Move::Double } else { or };
    if soft {
        return match total {
            19.. => Move::Stand,
            18 => double((3..=6).contains(&up), if up <= 8 { Move::Stand } else { Move::Hit }),
            17 => double((3..=6).contains(&up), Move::Hit),
            15 | 16 => double((4..=6).contains(&up), Move::Hit),
            13 | 14 => double((5..=6).contains(&up), Move::Hit),
            _ => Move::Hit,
        };
    }
    match total {
        17.. => Move::Stand,
        13..=16 if up <= 6 => Move::Stand,
        12 if (4..=6).contains(&up) => Move::Stand,
        11 => double(up <= 10, Move::Hit),
        10 => double(up <= 9, Move::Hit),
        9 => double((3..=6).contains(&up), Move::Hit),
        _ => Move::Hit,
    }
}

/// What a run of Igloo 21 has seen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Twentyone {
    /// Rounds dealt.
    pub hands: u64,
    /// Hands played out: each hand of a split is one.
    pub played: u64,
    /// `won + lost + pushed + surrendered == played`.
    pub won: u64,
    pub lost: u64,
    pub pushed: u64,
    pub surrendered: u64,
    /// Blackjacks dealt to the player, and those the dealer didn't have too.
    pub naturals: u64,
    pub naturals_paid: u64,
    /// Rounds in which the dealer had a hand left to beat, and busted then.
    pub dealer_busts: u64,
    pub dealer_played: u64,
    /// Play money staked and returned.
    pub put: u64,
    pub back: u64,
    /// The dealer's open card, ace to king.
    pub up: [u64; 13],
}

impl Twentyone {
    pub fn add(&mut self, o: &Twentyone) {
        for (mine, theirs) in [
            (&mut self.hands, o.hands),
            (&mut self.played, o.played),
            (&mut self.won, o.won),
            (&mut self.lost, o.lost),
            (&mut self.pushed, o.pushed),
            (&mut self.surrendered, o.surrendered),
            (&mut self.naturals, o.naturals),
            (&mut self.naturals_paid, o.naturals_paid),
            (&mut self.dealer_busts, o.dealer_busts),
            (&mut self.dealer_played, o.dealer_played),
            (&mut self.put, o.put),
            (&mut self.back, o.back),
        ] {
            *mine += theirs;
        }
        self.up.iter_mut().zip(o.up).for_each(|(a, b)| *a += b);
    }
}

/// A purse of play money beside a table.
#[derive(Default)]
struct Play {
    table: Table,
    put: u64,
    back: u64,
}

impl Bank for Play {
    fn table(&self) -> &Table {
        &self.table
    }
    fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }
    fn affords(&self, _: Stake) -> bool {
        true
    }
    fn take(&mut self, stake: Stake) {
        if let Stake::Shells(n) = stake {
            self.put += u64::from(n);
        }
    }
    fn give(&mut self, stake: Stake, times: u32) {
        if let Stake::Shells(n) = stake {
            self.back += u64::from(n) * u64::from(times);
        }
    }
}

/// Igloo 21 played by the book, a hand at a time.
pub struct TwentyoneRun {
    /// A new seed for every shoe.
    seeds: Rng,
    bank: Play,
    tally: Twentyone,
}

pub fn twentyone(seed: u64) -> TwentyoneRun {
    TwentyoneRun { seeds: Rng::new(seed), bank: Play::default(), tally: Twentyone::default() }
}

/// The move the book makes on the hand being played.
fn next_move(bank: &Play) -> Option<Move> {
    let round = bank.table.round.as_ref()?;
    let hand = &round.hands[round.active()?];
    Some(by_the_book(&hand.cards, round.dealer[0], blackjack::can_double(bank), blackjack::can_split(bank), blackjack::can_surrender(bank)))
}

impl TwentyoneRun {
    pub fn tally(&self) -> &Twentyone {
        &self.tally
    }

    pub fn run(&mut self, hands: u32) {
        for _ in 0..hands {
            self.one();
        }
    }

    fn one(&mut self) {
        let (bank, seeds) = (&mut self.bank, &mut self.seeds);
        // Never refused: no hand is left open, and play money doesn't run out.
        if blackjack::deal(bank, Stake::Shells(BET), || seeds.next_u64()).is_err() {
            return;
        }
        blackjack::decline(bank);
        while let Some(next) = next_move(bank) {
            match next {
                Move::Hit => blackjack::hit(bank),
                Move::Stand => blackjack::stand(bank),
                Move::Double => blackjack::double(bank),
                Move::Split => blackjack::split(bank),
                Move::Surrender => blackjack::surrender(bank),
            }
        }
        let Some(round) = &bank.table.round else { return };
        let t = &mut self.tally;
        t.hands += 1;
        (t.put, t.back) = (bank.put, bank.back);
        t.up[usize::from(round.dealer[0].rank() - 1)] += 1;
        let dealer_natural = blackjack::natural(&round.dealer);
        if round.hands.len() == 1 && blackjack::natural(&round.hands[0].cards) {
            t.naturals += 1;
            t.naturals_paid += u64::from(!dealer_natural);
        }
        let mut faced = false;
        for hand in &round.hands {
            t.played += 1;
            match hand.outcome {
                Some(Outcome::Blackjack | Outcome::EvenMoney) => t.won += 1,
                Some(Outcome::Push) => {
                    t.pushed += 1;
                    faced |= !blackjack::natural(&hand.cards);
                }
                Some(Outcome::Surrender) => t.surrendered += 1,
                Some(Outcome::Win) => {
                    t.won += 1;
                    faced = true;
                }
                Some(Outcome::Lose) => {
                    t.lost += 1;
                    faced = true;
                }
                Some(Outcome::Bust) | None => t.lost += 1,
            }
        }
        if faced && !dealer_natural {
            t.dealer_played += 1;
            t.dealer_busts += u64::from(blackjack::total(&round.dealer).0 > 21);
        }
    }
}

/// What a run of Hold'em has seen: two cards of one's own and five on the
/// table, every hand from a fresh deck.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Holdem {
    pub hands: u64,
    /// The best five of the seven, by `holdem::Category` (a royal flush is a
    /// straight flush).
    pub made: [u64; 9],
    pub pocket_pairs: u64,
}

impl Holdem {
    pub fn add(&mut self, o: &Holdem) {
        self.hands += o.hands;
        self.pocket_pairs += o.pocket_pairs;
        self.made.iter_mut().zip(o.made).for_each(|(a, b)| *a += b);
    }
}

pub struct HoldemRun {
    dice: Rng,
    tally: Holdem,
}

pub fn holdem(seed: u64) -> HoldemRun {
    HoldemRun { dice: Rng::new(seed), tally: Holdem::default() }
}

impl HoldemRun {
    pub fn tally(&self) -> &Holdem {
        &self.tally
    }

    pub fn run(&mut self, hands: u32) {
        for _ in 0..hands {
            let dice = &mut self.dice;
            let Some(mut deck) = Deck::shuffled(&mut |n| Some(dice.below(n))) else { return };
            let mut cards = [Card(0); 7];
            for card in &mut cards {
                let Some(next) = deck.draw() else { return };
                *card = next;
            }
            self.tally.hands += 1;
            self.tally.pocket_pairs += u64::from(cards[0].rank() == cards[1].rank());
            self.tally.made[best(&cards).rank.category() as usize] += 1;
        }
    }
}

// ------------------------------------------------------------------ Plinko ---

/// What one drop pays back on average, as a part of its chip: every path is as
/// likely as any other.
pub fn plinko_back() -> f64 {
    let tenths: u64 = (0u32..1 << ROWS).map(|p| PAYS[p.count_ones() as usize]).sum();
    tenths as f64 / 10.0 / f64::from(1u32 << ROWS)
}

/// The same with Mr. Walrus's arch, whose free chips share a tenth of all that
/// was dropped and fall like any other.
pub fn plinko_back_with_arch() -> f64 {
    plinko_back() * 1.1
}

/// How many of the 4,096 paths end in `slot`.
pub fn plinko_ways(slot: usize) -> u64 {
    (1..=slot as u64).fold(1, |n, i| n * (ROWS as u64 + 1 - i) / i)
}

/// The arch, as the game has it (`games::plinko`): drops that fill it, and the
/// free chips that share the tenth.
pub const PLINKO_FULL: u64 = 300;
pub const PLINKO_POUR: u64 = 90;
/// The play chip: a free one is then a whole third of it.
const CHIP: u64 = 30;

/// What a run of Plinko has seen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Plinko {
    /// Drops paid for.
    pub drops: u64,
    /// Where they landed, far left first.
    pub slots: [u64; ROWS + 1],
    /// Play money: put down, won back by those drops, and by the arch.
    pub put: u64,
    pub back: u64,
    pub arch: u64,
    /// Times the arch has poured.
    pub pours: u64,
}

pub struct PlinkoRun {
    seed: u64,
    drawn: u64,
    tally: Plinko,
}

pub fn plinko(seed: u64) -> PlinkoRun {
    PlinkoRun { seed: seed.max(1), drawn: 0, tally: Plinko::default() }
}

impl PlinkoRun {
    pub fn tally(&self) -> &Plinko {
        &self.tally
    }

    /// The next chip's slot, by the game's own draw.
    fn fall(&mut self) -> usize {
        self.drawn += 1;
        plinko::path(self.seed, self.drawn).count_ones() as usize
    }

    pub fn run(&mut self, drops: u32) {
        for _ in 0..drops {
            let slot = self.fall();
            let t = &mut self.tally;
            t.drops += 1;
            t.slots[slot] += 1;
            t.put += CHIP;
            t.back += CHIP * PAYS[slot] / 10;
            if t.drops.is_multiple_of(PLINKO_FULL) {
                let each = PLINKO_FULL * CHIP / 10 / PLINKO_POUR;
                for _ in 0..PLINKO_POUR {
                    let slot = self.fall();
                    self.tally.arch += each * PAYS[slot] / 10;
                }
                self.tally.pours += 1;
            }
        }
    }
}

/// A hot run, measured: `players` each start with 20 of one chip and drop it
/// until they can't, or 4,000 times, with the arch pouring. Returns "1 in how
/// many" ever held twice, and ever ten times, what they started with.
pub fn hot_run(players: u64) -> (f64, f64) {
    const ONE: u64 = 900;
    let (mut double, mut ten) = (0u64, 0u64);
    for player in 1..=players {
        let mut run = plinko(player.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1);
        let (mut purse, mut most, mut aside, mut fill) = (20 * ONE, 20 * ONE, 0, 0);
        for _ in 0..4000 {
            if purse < ONE || most >= 200 * ONE {
                break;
            }
            purse = purse - ONE + ONE * PAYS[run.fall()] / 10;
            (aside, fill) = (aside + ONE, fill + 1);
            if fill == PLINKO_FULL {
                let each = aside / 10 / PLINKO_POUR;
                (aside, fill) = (0, 0);
                for _ in 0..PLINKO_POUR {
                    purse += each * PAYS[run.fall()] / 10;
                }
            }
            most = most.max(purse);
        }
        double += u64::from(most >= 40 * ONE);
        ten += u64::from(most >= 200 * ONE);
    }
    (players as f64 / double.max(1) as f64, players as f64 / ten.max(1) as f64)
}

// ----------------------------------------------- The page's fixed numbers ---

/// How many hands of each the fixed "simulated" numbers are.
pub const SIM_HANDS: u64 = 20_000_000;
/// When they were played.
pub const SIM_DATE: &str = "2026-12-22";
/// They are this many runs side by side, from the start numbers 1, 2, 3, 4.
pub const SIM_LANES: u64 = 4;
/// What they gave (`odds::tests::twenty_million_hands_of_each`, which checks them).
pub const SIM_TWENTYONE: Twentyone = Twentyone {
    hands: 20_000_000,
    played: 20_565_274,
    won: 8_762_712,
    lost: 9_202_649,
    pushed: 1_706_626,
    surrendered: 893_287,
    naturals: 948_452,
    naturals_paid: 904_849,
    dealer_busts: 4_549_608,
    dealer_played: 14_629_271,
    put: 226_458_680,
    back: 225_681_530,
    up: [1_537_926, 1_540_846, 1_540_373, 1_539_507, 1_537_644, 1_539_358, 1_540_656, 1_537_139, 1_537_566, 1_538_510, 1_537_793, 1_535_306, 1_537_376],
};
pub const SIM_HOLDEM: Holdem = Holdem {
    hands: 20_000_000,
    made: [3_484_015, 8_766_028, 4_696_323, 965_106, 923_975, 605_104, 519_647, 33_667, 6_135],
    pocket_pairs: 1_177_533,
};

#[cfg(test)]
mod tests;

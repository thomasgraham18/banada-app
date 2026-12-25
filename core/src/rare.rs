//! Igloo 21's rare hands: twelve named ways to win, kept in a little book.
//! They bring no shells, ever.

use serde::{Deserialize, Serialize};

use crate::blackjack::{total, Card, Hand, Outcome, MAX_PLACES};

/// Common to rare (odds from 6 million rounds by the book).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rare {
    ThinIce,
    ColdSnap,
    Whisker,
    FamilyReunion,
    CleanSweep,
    SeeingDouble,
    Butterfingers,
    LongWayRound,
    SteppingStones,
    FullSled,
    Snowstorm,
    GoodCatch,
}

/// A card by its rank (1 ace to 13 king) and suit (snowflake, fish, moon, star).
const fn card(rank: u8, suit: u8) -> Card {
    Card(suit * 13 + rank - 1)
}

impl Rare {
    pub const ALL: [Rare; 12] = [
        Rare::ThinIce,
        Rare::ColdSnap,
        Rare::Whisker,
        Rare::FamilyReunion,
        Rare::CleanSweep,
        Rare::SeeingDouble,
        Rare::Butterfingers,
        Rare::LongWayRound,
        Rare::SteppingStones,
        Rare::FullSled,
        Rare::Snowstorm,
        Rare::GoodCatch,
    ];

    /// What a save calls it. Kept: changing one empties that line of the book.
    pub fn word(self) -> &'static str {
        match self {
            Rare::ThinIce => "thin_ice",
            Rare::ColdSnap => "cold_snap",
            Rare::Whisker => "whisker",
            Rare::FamilyReunion => "family_reunion",
            Rare::CleanSweep => "clean_sweep",
            Rare::SeeingDouble => "seeing_double",
            Rare::Butterfingers => "butterfingers",
            Rare::LongWayRound => "long_way_round",
            Rare::SteppingStones => "stepping_stones",
            Rare::FullSled => "full_sled",
            Rare::Snowstorm => "snowstorm",
            Rare::GoodCatch => "good_catch",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Rare::ThinIce => "Thin Ice",
            Rare::ColdSnap => "Cold Snap",
            Rare::Whisker => "By a Whisker",
            Rare::FamilyReunion => "Family Reunion",
            Rare::CleanSweep => "Clean Sweep",
            Rare::SeeingDouble => "Seeing Double",
            Rare::Butterfingers => "Butterfingers",
            Rare::LongWayRound => "The Long Way Round",
            Rare::SteppingStones => "Stepping Stones",
            Rare::FullSled => "Full Sled",
            Rare::Snowstorm => "Snowstorm",
            Rare::GoodCatch => "Good Catch",
        }
    }

    /// The rule, in one line.
    pub fn how(self) -> &'static str {
        match self {
            Rare::ThinIce => "Win with 12 or less.",
            Rare::ColdSnap => "A blackjack in one suit.",
            Rare::Whisker => "Your 21 beats his 20.",
            Rare::FamilyReunion => "Split, and win every hand.",
            Rare::CleanSweep => "All three hands win, and he doesn’t bust.",
            Rare::SeeingDouble => "Two blackjacks in one round.",
            Rare::Butterfingers => "He busts with six cards or more.",
            Rare::LongWayRound => "Five cards to 21.",
            Rare::SteppingStones => "Six, seven, eight.",
            Rare::FullSled => "Win with six cards or more.",
            Rare::Snowstorm => "Win with three aces.",
            Rare::GoodCatch => "Three sevens.",
        }
    }

    /// The cards the book shows for it.
    pub fn example(self) -> &'static [Card] {
        match self {
            Rare::ThinIce => const { &[card(10, 0), card(2, 1)] },
            Rare::ColdSnap => const { &[card(1, 0), card(13, 0)] },
            Rare::Whisker => const { &[card(8, 2), card(6, 1), card(7, 3)] },
            Rare::FamilyReunion => const { &[card(8, 1), card(8, 3)] },
            Rare::CleanSweep => const { &[card(10, 3), card(12, 1), card(13, 2)] },
            Rare::SeeingDouble => const { &[card(1, 3), card(1, 2)] },
            Rare::Butterfingers => const { &[card(2, 2), card(3, 1), card(2, 0), card(4, 3), card(5, 1), card(10, 2)] },
            Rare::LongWayRound => const { &[card(2, 0), card(3, 1), card(4, 2), card(5, 3), card(7, 0)] },
            Rare::SteppingStones => const { &[card(6, 1), card(7, 2), card(8, 3)] },
            Rare::FullSled => const { &[card(2, 0), card(2, 2), card(3, 1), card(3, 3), card(4, 0), card(5, 1)] },
            Rare::Snowstorm => const { &[card(1, 0), card(1, 1), card(1, 2), card(8, 0)] },
            Rare::GoodCatch => const { &[card(7, 1), card(7, 0), card(7, 3)] },
        }
    }
}

fn won(hand: &Hand) -> bool {
    matches!(hand.outcome, Some(Outcome::Win | Outcome::Blackjack | Outcome::EvenMoney))
}

/// The rare hands of a finished round, the rarest first. `places`: the hands
/// of each of your places that was played; `dealer`: all of his cards.
pub fn found(places: &[&[Hand]], dealer: &[Card]) -> Vec<Rare> {
    let (his, _) = total(dealer);
    let on: Vec<&[Hand]> = places.iter().copied().filter(|hands| !hands.is_empty()).collect();
    let mut got = Vec::new();
    let mut naturals = 0;
    for hands in &on {
        for hand in hands.iter().filter(|h| won(h)) {
            let cards = &hand.cards;
            // A two card 21 after a split is an ordinary win, not a blackjack.
            if matches!(hand.outcome, Some(Outcome::Blackjack | Outcome::EvenMoney)) {
                naturals += 1;
                if cards.len() == 2 && cards[0].suit() == cards[1].suit() {
                    got.push(Rare::ColdSnap);
                }
                continue;
            }
            let (mine, many) = (hand.total(), cards.len());
            let mut ranks: Vec<u8> = cards.iter().map(|c| c.rank()).collect();
            ranks.sort_unstable();
            let mut find = |yes: bool, rare| {
                if yes {
                    got.push(rare);
                }
            };
            find(mine <= 12, Rare::ThinIce);
            find(mine == 21 && his == 20, Rare::Whisker);
            find(many == 5 && mine == 21, Rare::LongWayRound);
            find(many >= 6, Rare::FullSled);
            find(ranks == [6, 7, 8], Rare::SteppingStones);
            find(ranks == [7, 7, 7], Rare::GoodCatch);
            find(ranks.iter().filter(|r| **r == 1).count() >= 3, Rare::Snowstorm);
        }
        if hands.len() > 1 && hands.iter().all(won) {
            got.push(Rare::FamilyReunion);
        }
    }
    if on.len() == MAX_PLACES && on.iter().all(|hands| hands.iter().all(won)) && his <= 21 {
        got.push(Rare::CleanSweep);
    }
    if naturals > 1 {
        got.push(Rare::SeeingDouble);
    }
    if his > 21 && dealer.len() >= 6 && on.iter().any(|hands| hands.iter().any(won)) {
        got.push(Rare::Butterfingers);
    }
    // Once each, the rarest first.
    got.sort_unstable_by(|a, b| b.cmp(a));
    got.dedup();
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    use Outcome::{Blackjack, Bust, EvenMoney, Lose, Push, Win};
    use Rare::*;

    /// A hand of these ranks, the suits taken in turn, that ended so.
    fn hand(ranks: &[u8], outcome: Outcome) -> Hand {
        let cards = ranks.iter().enumerate().map(|(i, r)| card(*r, (i % 4) as u8)).collect();
        Hand { cards, doubled: false, done: true, outcome: Some(outcome) }
    }

    fn suited(a: u8, b: u8, outcome: Outcome) -> Hand {
        Hand { cards: vec![card(a, 2), card(b, 2)], doubled: false, done: true, outcome: Some(outcome) }
    }

    fn his(ranks: &[u8]) -> Vec<Card> {
        ranks.iter().map(|r| card(*r, 0)).collect()
    }

    fn one(hands: &[Hand], dealer: &[u8]) -> Vec<Rare> {
        found(&[hands], &his(dealer))
    }

    /// Each hand by itself against him, won and then not.
    fn only(ranks: &[u8], dealer: &[u8], rare: Rare) {
        assert_eq!(one(&[hand(ranks, Win)], dealer), [rare], "{ranks:?}");
        for lost in [Lose, Push, Bust, Outcome::Surrender] {
            assert_eq!(one(&[hand(ranks, lost)], dealer), [], "{ranks:?} {lost:?}");
        }
    }

    #[test]
    fn one_hand_is_found_by_what_it_is_and_only_when_it_won() {
        only(&[10, 2], &[10, 6, 13], ThinIce);
        only(&[9, 5, 7], &[10, 12], Whisker);
        only(&[2, 3, 4, 5, 7], &[10, 8], LongWayRound);
        only(&[6, 7, 8], &[10, 9], SteppingStones);
        only(&[2, 2, 3, 3, 4, 5], &[10, 8], FullSled);
        only(&[1, 1, 1, 8], &[10, 9], Snowstorm);
        only(&[7, 7, 7], &[10, 9], GoodCatch);
    }

    #[test]
    fn a_near_miss_finds_nothing() {
        // Thirteen; his 19; five cards to 20 and four to 21; six, seven, nine;
        // two aces; two sevens and a six.
        for (ranks, dealer) in [
            (&[10u8, 3][..], &[10u8, 6, 13][..]),
            (&[9, 5, 7], &[10, 9]),
            (&[2, 3, 4, 5, 6], &[10, 9]),
            (&[2, 3, 6, 13], &[10, 9]),
            (&[6, 7, 9], &[10, 8]),
            (&[1, 1, 3, 4], &[10, 8]),
            (&[7, 7, 6], &[10, 9]),
        ] {
            assert_eq!(one(&[hand(ranks, Win)], dealer), [], "{ranks:?}");
        }
    }

    #[test]
    fn blackjacks_count_only_for_cold_snap_and_seeing_double() {
        assert_eq!(one(&[suited(1, 13, Blackjack)], &[10, 10]), [ColdSnap]);
        assert_eq!(one(&[suited(1, 13, EvenMoney)], &[1, 10]), [ColdSnap]);
        // Two suits, and a suited one that only pushed.
        assert_eq!(one(&[hand(&[1, 13], Blackjack)], &[10, 10]), []);
        assert_eq!(one(&[suited(1, 13, Push)], &[1, 10]), []);
        // A split 21 in one suit is no blackjack, but it can beat his 20.
        assert_eq!(one(&[suited(1, 13, Win)], &[10, 10]), [Whisker]);
        let two = [&[hand(&[1, 13], Blackjack)][..], &[hand(&[1, 12], EvenMoney)][..]];
        assert_eq!(found(&two, &his(&[1, 9])), [SeeingDouble]);
        let near = [&[hand(&[1, 13], Blackjack)][..], &[hand(&[1, 12], Push)][..]];
        assert_eq!(found(&near, &his(&[1, 13])), []);
    }

    #[test]
    fn a_family_is_a_split_place_that_won_every_hand() {
        assert_eq!(one(&[hand(&[8, 10], Win), hand(&[8, 11], Win)], &[10, 7]), [FamilyReunion]);
        for other in [Lose, Push, Bust] {
            assert_eq!(one(&[hand(&[8, 10], Win), hand(&[8, 11], other)], &[10, 7]), []);
        }
        // Two places are not a split.
        let two = [&[hand(&[8, 10], Win)][..], &[hand(&[8, 11], Win)][..]];
        assert_eq!(found(&two, &his(&[10, 7])), []);
    }

    #[test]
    fn a_sweep_is_three_places_all_won_without_his_bust() {
        let win = [hand(&[10, 9], Win)];
        let (lose, push) = ([hand(&[10, 6], Lose)], [hand(&[10, 7], Push)]);
        let three = [&win[..], &win, &win];
        assert_eq!(found(&three, &his(&[10, 7])), [CleanSweep]);
        assert_eq!(found(&three, &his(&[10, 6, 13])), []);
        assert_eq!(found(&three[..2], &his(&[10, 7])), []);
        for other in [&lose, &push] {
            assert_eq!(found(&[&win[..], &win, other], &his(&[10, 7])), []);
        }
    }

    #[test]
    fn butterfingers_needs_six_cards_of_his_and_a_won_hand() {
        let six = [2, 3, 2, 4, 5, 10];
        assert_eq!(one(&[hand(&[10, 9], Win)], &six), [Butterfingers]);
        // Five cards; six that don't bust; nothing of yours won.
        assert_eq!(one(&[hand(&[10, 9], Win)], &[2, 3, 4, 5, 10]), []);
        assert_eq!(one(&[hand(&[10, 9], Win)], &[2, 3, 2, 4, 5, 3]), []);
        assert_eq!(one(&[hand(&[10, 9, 5], Bust)], &six), []);
    }

    #[test]
    fn the_rarest_comes_first_and_each_once() {
        // Three sevens twice on a split, and he busts with six.
        let hands = [hand(&[7, 7, 7], Win), hand(&[7, 7, 7], Win)];
        assert_eq!(one(&hands, &[2, 3, 2, 4, 5, 10]), [GoodCatch, Butterfingers, FamilyReunion]);
        assert!(Rare::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn every_example_shows_its_rule_and_every_word_is_its_own() {
        for rare in Rare::ALL {
            assert!((2..=6).contains(&rare.example().len()));
            assert!(rare.example().iter().all(|c| c.0 < 52));
            assert_eq!(serde_json::to_value(rare).ok().and_then(|v| v.as_str().map(str::to_owned)), Some(rare.word().to_owned()));
        }
    }
}

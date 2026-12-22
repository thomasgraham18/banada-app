use std::collections::HashSet;

use crate::holdem::{best, words_so_far, Card, Category, Rng};

/// "As Td 9m": rank, then s(nowflake), f(ish), m(oon) or t (star).
pub(super) fn cards(text: &str) -> Vec<Card> {
    text.split_whitespace()
        .map(|c| {
            let rank = "A23456789TJQK".find(&c[..1]).unwrap();
            let suit = "sfmt".find(&c[1..]).unwrap();
            Card((suit * 13 + rank) as u8)
        })
        .collect()
}

fn hand(text: &str) -> crate::holdem::Best {
    best(&cards(text))
}

#[test]
fn every_five_card_hand_is_sorted_into_its_category() {
    let mut counts = [0u32; 9];
    let mut ranks = HashSet::new();
    for a in 0..52 {
        for b in a + 1..52 {
            for c in b + 1..52 {
                for d in c + 1..52 {
                    for e in d + 1..52 {
                        let rank = best(&[Card(a), Card(b), Card(c), Card(d), Card(e)]).rank;
                        counts[rank.category() as usize] += 1;
                        ranks.insert(rank);
                    }
                }
            }
        }
    }
    // The known numbers for a pack of 52.
    assert_eq!(counts, [1_302_540, 1_098_240, 123_552, 54_912, 10_200, 5_108, 3_744, 624, 40]);
    assert_eq!(ranks.len(), 7_462);
}

#[test]
fn seven_cards_give_the_best_of_their_twenty_one_fives() {
    let mut dice = Rng::new(7);
    for _ in 0..3000 {
        let mut pack: Vec<Card> = (0..52).map(Card).collect();
        let seven: Vec<Card> =
            (0..7).map(|_| pack.swap_remove(dice.below(pack.len() as u32) as usize)).collect();
        let mut top = None;
        for skip in 0..7 {
            for other in skip + 1..7 {
                let five: Vec<Card> =
                    (0..7).filter(|&i| i != skip && i != other).map(|i| seven[i]).collect();
                top = top.max(Some(best(&five).rank));
            }
        }
        let got = best(&seven);
        assert_eq!(Some(got.rank), top, "{seven:?}");
        assert_eq!(best(&got.five).rank, got.rank, "{seven:?}");
        assert!(got.five.iter().all(|c| seven.contains(c)));
    }
}

#[test]
fn kickers_decide() {
    assert!(hand("Ks Kf Am 7t 2s").rank > hand("Km Kt Qs 7f 2f").rank);
    assert!(hand("Ks Kf Am 7t 3s").rank > hand("Km Kt As 7f 2f").rank);
    assert!(hand("9s 9f 4m 4t Ks").rank > hand("9m 9t 4s 4f Qs").rank);
    assert_eq!(hand("9s 9f 4m 4t Ks 3s 2f").rank, hand("9m 9t 4s 4f Kf").rank);
}

#[test]
fn wheel_and_steel_wheel() {
    let wheel = hand("As 2f 3m 4t 5s Kf Qm");
    assert_eq!(wheel.rank.category(), Category::Straight);
    assert_eq!(wheel.words(), "Straight, five high");
    assert!(wheel.rank < hand("2f 3m 4t 5s 6s").rank);
    let steel = hand("Am 2m 3m 4m 5m 9s 9f");
    assert_eq!(steel.rank.category(), Category::StraightFlush);
    assert_eq!(steel.words(), "Straight flush, five high, moons");
    assert!(steel.rank < hand("2s 3s 4s 5s 6s").rank);
    // The ace doesn't wrap round.
    assert_eq!(hand("Qs Kf Am 2t 3s").rank.category(), Category::HighCard);
}

#[test]
fn two_three_of_a_kinds_make_a_full_house() {
    let full = hand("7s 7f 7m Js Jf Jm 2t");
    assert_eq!(full.rank.category(), Category::FullHouse);
    assert_eq!(full.words(), "Full house, jacks over sevens");
}

#[test]
fn six_card_flush_uses_the_best_five() {
    let flush = hand("2m 5m 8m 9m Jm Km As");
    assert_eq!(flush.five.to_vec(), cards("Km Jm 9m 8m 5m"));
    assert_eq!(flush.words(), "Flush, moons");
}

#[test]
fn hands_are_named_by_their_ranks() {
    for (held, words) in [
        ("As Kf", "High card, ace"),
        ("6s 6f", "Pair of sixes"),
        ("Ks Kf 9m 9t 2s", "Two pair, kings and nines"),
        ("7s 7f 7m Kt 2s", "Three of a kind, sevens"),
        ("5s 6f 7m 8t 9s", "Straight, nine high"),
        ("2s 2f 2m 2t As", "Four of a kind, twos"),
        ("Tt Jt Qt Kt At", "Straight flush, ace high, stars"),
    ] {
        assert_eq!(words_so_far(&cards(held)), words);
    }
}

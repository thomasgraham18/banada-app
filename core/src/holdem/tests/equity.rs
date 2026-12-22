use super::super::{known_equity, Card, Deck, Hand, Move};

/// A card of this rank (1 = ace) in this suit.
fn c(rank: u8, suit: u8) -> Card {
    Card(suit * 13 + rank - 1)
}

#[test]
fn well_known_matchups() {
    let near = |got: u32, want: u32| assert!(got.abs_diff(want) <= 25, "{got} for {want}");
    let aces = [c(1, 0), c(1, 1)];
    let kings = [c(13, 2), c(13, 3)];
    near(known_equity(&[aces, kings], &[]), 818);
    near(known_equity(&[kings, aces], &[]), 182);
    near(known_equity(&[[c(1, 0), c(13, 0)], [c(12, 1), c(12, 2)]], &[]), 461);
    assert_eq!(known_equity(&[aces, kings], &[]), known_equity(&[aces, kings], &[]));
    // On the turn the two kings left are all that helps them: 42 of 44.
    assert_eq!(known_equity(&[aces, kings], &[c(2, 0), c(7, 1), c(9, 2), c(3, 3)]), 955);
    // The board plays for both.
    let board = [c(10, 0), c(11, 0), c(12, 0), c(13, 0), c(1, 0)];
    assert_eq!(known_equity(&[[c(2, 1), c(3, 1)], [c(4, 1), c(5, 1)]], &board), 500);
}

/// Run with `--release --ignored --nocapture`: it must stay near 10 ms, since
/// the UI thread asks once per all-in.
#[test]
#[ignore]
fn how_long_it_takes() {
    let hands: Vec<[Card; 2]> = (0..6).map(|i| [Card(i * 2), Card(i * 2 + 1)]).collect();
    for n in [2, 6] {
        for board in [&[][..], &[c(2, 2), c(7, 3), c(9, 2)]] {
            let start = std::time::Instant::now();
            let got = known_equity(&hands[..n], board);
            println!("{n} hands, {} board cards: {:?} ({got})", board.len(), start.elapsed());
        }
    }
}

#[test]
fn where_the_betting_stopped() {
    // Blinds larger than the stacks: nothing to bet from the deal.
    let full: Vec<Card> = (0..52).map(Card).collect();
    let hand = Hand::deal(&[5, 10, 0, 0, 0, 0], 0, (10, 20), Deck::stacked(&full)).unwrap();
    assert_eq!(hand.closed_at(), Some(0));

    let mut hand = Hand::deal(&[1000, 1000, 0, 0, 0, 0], 0, (10, 20), Deck::stacked(&full)).unwrap();
    hand.play(0, Move::Call).unwrap();
    hand.play(1, Move::Check).unwrap();
    assert!(hand.next_street());
    hand.play(1, Move::Raise { to: 980 }).unwrap();
    assert_eq!(hand.closed_at(), None);
    hand.play(0, Move::Call).unwrap();
    assert_eq!(hand.closed_at(), Some(3));
    while hand.next_street() {}
    assert_eq!(hand.closed_at(), Some(3));
}

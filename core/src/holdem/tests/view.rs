use super::rank::cards;
use crate::holdem::{
    decide, mine, table, Card, Deck, Game, Hand, Mine, Move, Rng, Shown, Style, Who, REGULARS,
    SEATS,
};

fn deck(dice: &mut Rng) -> Deck {
    Deck::shuffled(&mut |n| Some(dice.below(n))).unwrap()
}

fn deal(stacks: [u32; SEATS]) -> Hand {
    Hand::deal(&stacks, 0, (10, 20), deck(&mut Rng::new(5))).unwrap()
}

/// The same hand with every card `keep` may not see replaced.
fn swapped(hand: &Hand, keep: Option<usize>, shown: &Shown, dice: &mut Rng) -> Hand {
    let open = table(hand, 1, shown);
    let own = keep.map_or(Vec::new(), |s| mine(hand, s).cards);
    let mut used = [hand.board(), &own].concat();
    used.extend(open.seats.iter().flat_map(|s| s.cards.clone()));
    let mut rest: Vec<Card> = (0..52).map(Card).filter(|c| !used.contains(c)).collect();
    for i in (1..rest.len()).rev() {
        rest.swap(i, dice.below(i as u32 + 1) as usize);
    }
    let holes: Vec<(usize, [Card; 2])> = (0..SEATS)
        .filter(|&i| Some(i) != keep && open.seats[i].cards.is_empty() && !open.seats[i].out)
        .map(|i| (i, [rest.pop().unwrap(), rest.pop().unwrap()]))
        .collect();
    let mut other = hand.clone();
    other.rig(&holes, &rest);
    other
}

#[test]
fn the_swap_test_nothing_hidden_reaches_the_table_or_another_seat() {
    let mut dice = Rng::new(11);
    for game_no in 0..20 {
        let who = |i: usize| Some(REGULARS[(i + game_no) % 8].who());
        let mut game = Game::new(std::array::from_fn(who), 0).unwrap();
        while !game.over() && game.hand_no() < 30 {
            assert!(game.next_hand(deck(&mut dice)));
            loop {
                let hand = game.hand().unwrap();
                let shown = Shown::of(hand, [0; SEATS]);
                let view = table(hand, game.hand_no(), &shown);
                for keep in [None, Some(0), Some(3)] {
                    let other = swapped(hand, keep, &shown, &mut dice);
                    let shown = Shown::of(&other, [0; SEATS]);
                    // Cards to come differ, but none has been dealt.
                    assert_eq!(table(&other, game.hand_no(), &shown), view);
                    if let Some(seat) = keep {
                        assert_eq!(mine(&other, seat), mine(hand, seat));
                    }
                }
                if hand.is_over() {
                    break;
                }
                let Some(seat) = hand.turn() else {
                    assert!(game.hand_mut().unwrap().next_street());
                    continue;
                };
                let style = Style::of(game.who(seat).unwrap());
                let play = decide(&view, &mine(hand, seat), &style, &mut dice).play;
                game.play(seat, play).unwrap();
            }
            assert!(game.settle());
            // And once it is finished, shown or folded.
            let hand = game.hand().unwrap();
            let shown = Shown::of(hand, [0; SEATS]);
            let view = table(hand, 1, &shown);
            let other = swapped(hand, None, &shown, &mut dice);
            let again = table(&other, 1, &Shown::of(&other, [0; SEATS]));
            // A showdown's words come from the outcome, which is unchanged.
            assert_eq!(again, view);
        }
    }
}

fn open(hand: &Hand, chose: [u8; SEATS]) -> Vec<usize> {
    table(hand, 1, &Shown::of(hand, chose)).seats.iter().map(|s| s.cards.len()).collect()
}

#[test]
fn a_hand_won_by_folding_opens_only_what_the_winner_chose() {
    let mut hand = deal([1000, 1000, 1000, 0, 0, 0]);
    // Choosing early does nothing.
    assert_eq!(open(&hand, [3; SEATS]), [0; SEATS]);
    hand.play(0, Move::Fold).unwrap();
    hand.play(1, Move::Fold).unwrap();
    assert_eq!(open(&hand, [0; SEATS]), [0; SEATS]);
    // Folded seats can't show.
    assert_eq!(open(&hand, [3, 3, 2, 0, 0, 0]), [0, 0, 1, 0, 0, 0]);
    let second = table(&hand, 1, &Shown::of(&hand, [0, 0, 2, 0, 0, 0])).seats[2].cards.clone();
    assert_eq!(second, mine(&hand, 2).cards[1..]);
    hand.finish().unwrap();
    assert_eq!(open(&hand, [0; SEATS]), [0; SEATS]);
    let end = table(&hand, 1, &Shown::default()).end.unwrap();
    assert_eq!(end.words, vec![String::new(); SEATS]);
}

#[test]
fn an_all_in_runout_opens_the_live_hands_before_the_cards_come() {
    let mut hand = deal([500, 500, 1000, 0, 0, 0]);
    hand.play(0, Move::Raise { to: 500 }).unwrap();
    assert_eq!(open(&hand, [0; SEATS]), [0; SEATS]);
    hand.play(1, Move::Call).unwrap();
    hand.play(2, Move::Fold).unwrap();
    assert_eq!(hand.board().len(), 0);
    assert_eq!(open(&hand, [0; SEATS]), [2, 2, 0, 0, 0, 0]);
    while hand.next_street() {
        assert_eq!(open(&hand, [0; SEATS]), [2, 2, 0, 0, 0, 0]);
    }
    hand.finish().unwrap();
    assert_eq!(open(&hand, [0; SEATS]), [2, 2, 0, 0, 0, 0]);
}

#[test]
fn mine_holds_the_cards_also_after_folding_and_names_them() {
    let mut hand = deal([1000, 1000, 1000, 0, 0, 0]);
    hand.rig(&[(0, cards("As Af").try_into().unwrap())], &cards("2s 7f 9m"));
    let own: Mine = mine(&hand, 0);
    assert_eq!((own.cards.len(), own.words.as_str()), (2, "Pair of aces"));
    assert!(own.legal.is_some() && mine(&hand, 1).legal.is_none());
    hand.play(0, Move::Fold).unwrap();
    assert_eq!(mine(&hand, 0).cards, own.cards);
    assert!(mine(&hand, 4).cards.is_empty());
}

#[test]
fn a_restored_game_deals_the_same_hand_and_goes_on_the_same() {
    let who = |i: usize| Some(REGULARS[i].who());
    let seats: [Option<Who>; SEATS] = std::array::from_fn(who);
    let mut game = Game::new(seats.clone(), 2).unwrap();
    let mut saved: Option<Game> = None;
    let mut dice = Rng::new(9);
    while !game.over() {
        let hand_no = game.hand_no() + 1;
        let seed = u64::from(hand_no) * 77;
        assert!(game.next_hand(deck(&mut Rng::new(seed))));
        let mut again =
            Game::restore(seats.clone(), *game.stacks(), game.button(), hand_no, game.out())
                .unwrap();
        assert!(again.next_hand(deck(&mut Rng::new(seed))));
        for g in [&again].into_iter().chain(&saved) {
            assert_eq!((g.button(), g.hand_no(), g.blinds()), (game.button(), hand_no, game.blinds()));
        }
        assert_eq!(mine(again.hand().unwrap(), 0), mine(game.hand().unwrap(), 0));
        while !game.hand().unwrap().is_over() {
            let hand = game.hand().unwrap();
            let Some(seat) = hand.turn() else {
                game.hand_mut().unwrap().next_street();
                again.hand_mut().unwrap().next_street();
                continue;
            };
            let view = table(hand, hand_no, &Shown::of(hand, [0; SEATS]));
            let style = Style::of(game.who(seat).unwrap());
            let play = decide(&view, &mine(hand, seat), &style, &mut dice).play;
            game.play(seat, play).unwrap();
            again.play(seat, play).unwrap();
        }
        assert!(game.settle() && again.settle());
        assert_eq!((again.stacks(), again.out(), again.over()), (game.stacks(), game.out(), game.over()));
        saved = None;
    }
    let stacks = [6000, 0, 0, 0, 0, 0];
    assert!(Game::restore(seats.clone(), stacks, 0, 5, &[1, 2, 3, 4, 5]).is_none());
    assert!(Game::restore(seats, [3000, 3000, 0, 0, 0, 0], 0, 5, &[2, 3, 4]).is_none());
}

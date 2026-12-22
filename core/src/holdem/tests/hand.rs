use super::rank::cards;
use crate::holdem::{
    Card, Deck, Hand, Legal, Move, Refused, Rng, Secret, Street, BLINDS, SEATS,
};

use Move::{Call, Check, Fold};

fn raise(to: u32) -> Move {
    Move::Raise { to }
}

fn deck(dice: &mut Rng) -> Deck {
    Deck::shuffled(&mut |n| Some(dice.below(n))).unwrap()
}

fn stacks(of: &[u32]) -> [u32; SEATS] {
    std::array::from_fn(|i| of.get(i).copied().unwrap_or(0))
}

/// Blinds 10/20.
fn deal(of: &[u32], button: usize) -> Hand {
    Hand::deal(&stacks(of), button, (10, 20), deck(&mut Rng::new(1))).unwrap()
}

fn rig(hand: &mut Hand, holes: &[&str], board: &str) {
    let holes: Vec<(usize, [Card; 2])> = holes
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.is_empty())
        .map(|(i, h)| (i, cards(h).try_into().unwrap()))
        .collect();
    hand.rig(&holes, &cards(board));
}

fn play(hand: &mut Hand, moves: &[(usize, Move)]) {
    for &(seat, mv) in moves {
        assert_eq!(hand.turn(), Some(seat), "before {seat} {mv:?}");
        hand.play(seat, mv).unwrap_or_else(|e| panic!("{seat} {mv:?}: {e:?}"));
    }
}

/// Deal what is left, checking or calling.
fn to_the_end(hand: &mut Hand) {
    while !hand.is_over() {
        if let Some(seat) = hand.turn() {
            let mv = if hand.legal(seat).check { Check } else { Call };
            hand.play(seat, mv).unwrap();
        } else {
            assert!(hand.next_street());
        }
    }
}

const DRY: &str = "2s 7f 9m Jt 3s";

#[test]
fn three_all_ins_short_stack_wins_only_the_main_pot() {
    let mut hand = deal(&[900, 500, 100], 0);
    rig(&mut hand, &["Qs Qf", "Ks Kf", "As Af"], DRY);
    play(&mut hand, &[(0, raise(900)), (1, Call), (2, Call)]);
    assert_eq!(hand.turn(), None);
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    assert_eq!(end.returned, Some((0, 400)));
    assert_eq!(end.won, stacks(&[0, 800, 300]));
    assert_eq!(end.stacks, stacks(&[400, 800, 300]));
}

#[test]
fn four_all_ins_of_different_sizes_and_a_folded_seats_chips_stay_in() {
    let mut hand = deal(&[1000, 100, 200, 300, 400], 0);
    rig(&mut hand, &["", "As Af", "Ks Kf", "Qs Qf", "Js Jf"], "2s 7f 9m 4t 3s");
    // Seat 3 is first after the big blind (seat 2).
    play(&mut hand, &[(3, raise(300)), (4, raise(400)), (0, Call), (1, Call), (2, Call)]);
    // Only seat 0 has chips left, and it has called.
    assert_eq!(hand.turn(), None);
    assert!(hand.next_street());
    assert!(hand.no_more_betting());
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    let amounts: Vec<u32> = end.pots.iter().map(|p| p.amount).collect();
    assert_eq!(amounts, [500, 400, 300, 200]);
    assert_eq!(end.won, stacks(&[0, 500, 400, 300, 200]));

    // A seat that folds after putting chips in leaves them there.
    let mut hand = deal(&[600, 600, 100], 0);
    rig(&mut hand, &["As Af", "Ks Kf", "Qs Qf"], DRY);
    play(&mut hand, &[(0, raise(60)), (1, Call), (2, raise(100)), (0, Call), (1, Call)]);
    assert!(hand.next_street());
    play(&mut hand, &[(1, raise(50)), (0, raise(200)), (1, Fold)]);
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    assert_eq!(end.returned, Some((0, 150)));
    assert_eq!(end.won, stacks(&[400]));
    assert_eq!(end.stacks, stacks(&[850, 450, 0]));
}

#[test]
fn the_uncalled_part_comes_back_and_does_not_count_as_won() {
    let mut hand = deal(&[1000, 1000, 1000], 0);
    play(&mut hand, &[(0, raise(300)), (1, Fold), (2, Fold)]);
    assert!(hand.is_over() && !hand.waiting_for_street());
    assert!(!hand.next_street());
    assert!(hand.board().is_empty());
    let end = hand.finish().unwrap();
    assert_eq!(end.returned, Some((0, 280)));
    assert_eq!(end.won, stacks(&[50]));
    assert_eq!(end.stacks, stacks(&[1030, 990, 980]));
    assert!(!end.showdown && end.best.iter().all(Option::is_none));
    // Asked again, nothing more is paid.
    assert_eq!(hand.finish(), Some(end));
    assert_eq!(hand.seat(0).unwrap().stack, 1030);
}

/// Three seats; 0 raises to 100 and 1 calls, then 2 is all-in for `short`.
fn short_raise(short: u32) -> Hand {
    let mut hand = deal(&[1000, 1000, short], 0);
    play(&mut hand, &[(0, raise(100)), (1, Call), (2, raise(short))]);
    hand
}

#[test]
fn a_short_all_in_raise_lets_those_who_acted_only_call_or_fold() {
    let mut hand = short_raise(150);
    assert_eq!(hand.legal(0), Legal { check: false, call: Some(50), raise: None });
    assert_eq!(hand.play(0, raise(400)), Err(Refused::NotAllowed));
    play(&mut hand, &[(0, Call)]);
    assert_eq!(hand.legal(1).raise, None);
}

#[test]
fn one_still_to_act_may_raise_after_a_short_all_in() {
    let mut hand = deal(&[1000, 1000, 1000, 150], 0);
    play(&mut hand, &[(3, raise(150))]);
    // Nobody before it has acted.
    assert_eq!(hand.legal(0).raise, Some((280, 1000)));
    let mut hand = deal(&[150, 1000, 1000, 1000], 1);
    play(&mut hand, &[(0, raise(150))]);
    assert_eq!(hand.turn(), Some(1));
    assert_eq!(hand.legal(1).raise, Some((280, 1000)));
}

#[test]
fn two_short_all_ins_that_add_up_to_a_full_raise_reopen_it() {
    // 0 raises to 100 (a raise of 80); 3 makes it 150 and 4 makes it 190.
    let mut hand = deal(&[1000, 1000, 1000, 150, 190], 0);
    play(&mut hand, &[(3, Call), (4, Call), (0, raise(100)), (1, Fold), (2, Call)]);
    play(&mut hand, &[(3, raise(150)), (4, raise(190))]);
    assert_eq!(hand.legal(0).raise, Some((270, 1000)));
    play(&mut hand, &[(0, Call)]);
    assert_eq!(hand.legal(2).raise, Some((270, 1000)));
}

#[test]
fn the_minimum_raise_after_a_raise_a_re_raise_and_a_short_all_in() {
    let mut hand = deal(&[1000, 1000, 1000, 1000, 230], 0);
    assert_eq!(hand.legal(3).raise, Some((40, 1000)));
    assert_eq!(hand.play(3, raise(39)), Err(Refused::NotAllowed));
    assert_eq!(hand.play(3, raise(1001)), Err(Refused::NotAllowed));
    assert_eq!(hand.play(3, Check), Err(Refused::NotAllowed));
    assert_eq!(hand.play(4, Fold), Err(Refused::NotYourTurn));
    assert_eq!(hand.play(99, Fold), Err(Refused::NotYourTurn));
    assert_eq!(hand.step(), 0);
    play(&mut hand, &[(3, raise(60))]);
    assert_eq!(hand.legal(4).raise, Some((100, 230)));
    play(&mut hand, &[(4, Call), (0, raise(200))]);
    assert_eq!(hand.legal(1).raise, Some((340, 1000)));
    play(&mut hand, &[(1, Fold), (2, Fold), (3, Call)]);
    // All-in for 30 more: the bet grows, the least raise doesn't.
    play(&mut hand, &[(4, Call)]);
    assert_eq!(hand.step(), 7);
    assert!(hand.next_street());
    // A new street starts at the big blind again.
    assert_eq!(hand.legal(3).raise, Some((20, 800)));

    let mut hand = deal(&[1000, 1000, 1000, 1000, 230], 0);
    play(&mut hand, &[(3, raise(200)), (4, raise(230))]);
    assert_eq!(hand.legal(0).raise, Some((410, 1000)));
}

#[test]
fn heads_up_the_button_posts_small_acts_first_before_the_flop_and_last_after() {
    let mut hand = deal(&[0, 1000, 0, 0, 1000], 4);
    assert_eq!((hand.small_blind(), hand.big_blind()), (4, 1));
    assert_eq!(hand.seat(4).unwrap().street_bet, 10);
    play(&mut hand, &[(4, Call)]);
    // The big blind keeps its option.
    assert_eq!(hand.legal(1), Legal { check: true, call: None, raise: Some((40, 1000)) });
    play(&mut hand, &[(1, Check)]);
    while !hand.is_over() {
        assert!(hand.next_street());
        play(&mut hand, &[(1, Check), (4, Check)]);
    }
    assert_eq!(hand.street(), Street::River);
}

#[test]
fn odd_chips_in_the_main_and_a_side_pot_across_the_tables_end() {
    // Button on seat 4: left of it is 5, then 0, 1, 2...
    let of = stacks(&[100, 0, 35, 0, 100, 100]);
    let mut hand = Hand::deal(&of, 4, (5, 10), deck(&mut Rng::new(1))).unwrap();
    // 0 and 2 and 5 play the board; 4 folds after putting chips in.
    rig(&mut hand, &["2s 3f", "", "2f 3m", "", "4s 4f", "2m 3t"], "Ts Jf Qm Kt As");
    // Blinds 5 and 0, so 2 is first.
    play(&mut hand, &[(2, raise(35)), (4, Call), (5, Call), (0, Call)]);
    assert!(hand.next_street());
    play(&mut hand, &[(5, raise(10)), (0, Call), (4, raise(33))]);
    play(&mut hand, &[(5, Call), (0, Call)]);
    assert!(hand.next_street());
    play(&mut hand, &[(5, Check), (0, Check), (4, raise(10))]);
    play(&mut hand, &[(5, Call), (0, Call)]);
    assert!(hand.next_street());
    play(&mut hand, &[(5, raise(10)), (0, Call), (4, Fold)]);
    let end = hand.finish().unwrap();
    let amounts: Vec<u32> = end.pots.iter().map(|p| p.amount).collect();
    assert_eq!(amounts, [140, 149]);
    assert_eq!(end.pots[0].winners, [5, 0, 2]);
    assert_eq!(end.pots[1].winners, [5, 0]);
    assert_eq!(end.won, [47 + 74, 0, 46, 0, 0, 47 + 75]);
}

#[test]
fn a_blind_bigger_than_the_stack() {
    // The big blind has 5: the others still call 20.
    let mut hand = deal(&[1000, 1000, 5], 0);
    assert!(hand.seat(2).unwrap().all_in);
    assert_eq!(hand.legal(0).call, Some(20));
    play(&mut hand, &[(0, Call)]);
    assert_eq!(hand.legal(1).call, Some(10));
    play(&mut hand, &[(1, Fold)]);
    assert!(hand.waiting_for_street() && hand.no_more_betting());
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    assert_eq!(end.returned, Some((0, 10)));
    assert_eq!(end.stacks.iter().sum::<u32>(), 2005);

    // The only one left with chips owes no more than what is against it.
    let mut hand = deal(&[1000, 1000, 5], 0);
    play(&mut hand, &[(0, Fold)]);
    assert_eq!(hand.turn(), None);
    assert!(hand.no_more_betting());
}

#[test]
fn both_blinds_all_in() {
    let mut hand = deal(&[8, 15], 0);
    assert_eq!(hand.turn(), None);
    assert!(hand.no_more_betting());
    to_the_end(&mut hand);
    assert_eq!(hand.board().len(), 5);
    let end = hand.finish().unwrap();
    assert_eq!(end.returned, Some((1, 7)));
    assert_eq!(end.pots.iter().map(|p| p.amount).sum::<u32>(), 16);
}

#[test]
fn everyone_all_in_before_the_flop() {
    let mut hand = deal(&[500; 6], 0);
    play(&mut hand, &[(3, raise(500)), (4, Call), (5, Call), (0, Call), (1, Call), (2, Call)]);
    assert!(hand.waiting_for_street() && hand.no_more_betting());
    assert_eq!(hand.finish(), None);
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    assert_eq!(end.pots.len(), 1);
    assert_eq!(end.stacks.iter().sum::<u32>(), 3000);
}

#[test]
fn a_runout_deals_five_board_cards_asks_no_turn_and_offers_nothing() {
    let mut hand = deal(&[300, 1000], 0);
    assert!(!hand.no_more_betting());
    play(&mut hand, &[(0, raise(300))]);
    assert!(!hand.no_more_betting());
    play(&mut hand, &[(1, Call)]);
    for cards in [3, 4, 5] {
        assert!(hand.no_more_betting());
        assert!(hand.next_street());
        assert_eq!(hand.board().len(), cards);
        assert_eq!(hand.turn(), None);
        assert!((0..SEATS).all(|s| hand.legal(s) == Legal::default()));
    }
    assert!(hand.is_over() && !hand.next_street());
}

#[test]
fn the_board_plays_and_everyone_splits() {
    let mut hand = deal(&[1000, 1000, 1000], 0);
    rig(&mut hand, &["2s 3f", "2f 3m", "2m 3t"], "Ts Jf Qm Kt As");
    to_the_end(&mut hand);
    let end = hand.finish().unwrap();
    assert!(end.showdown);
    assert_eq!(end.won, stacks(&[20, 20, 20]));
}

#[test]
fn all_cards_dealt_are_different() {
    let mut hand = deal(&[1000; 6], 2);
    to_the_end(&mut hand);
    let mut seen: Vec<u8> = hand.board().iter().map(|c| c.0).collect();
    seen.extend((0..SEATS).flat_map(|s| hand.hole(s).unwrap()).map(|c| c.0));
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 17);
}

#[test]
fn a_secret_prints_hidden_and_a_broken_source_deals_nothing() {
    assert_eq!(format!("{:?}", Secret::new(41)), "hidden");
    assert!(Deck::shuffled(&mut |_| None).is_none());
    assert!(Deck::shuffled(&mut Some).is_none());
    assert_eq!(crate::holdem::below(10, &mut || Some(u64::MAX)), None);
    assert_eq!(crate::holdem::below(0, &mut || Some(1)), None);
    assert_eq!(crate::holdem::below(10, &mut || Some(123)), Some(3));
}

/// A random move among the legal ones.
pub(super) fn any_move(legal: Legal, dice: &mut Rng) -> Move {
    match dice.below(10) {
        0 => Fold,
        1..=3 if legal.raise.is_some() => {
            let (low, high) = legal.raise.unwrap();
            raise(match dice.below(4) {
                0 => high,
                1 => low,
                _ => low + dice.below(high - low + 1),
            })
        }
        _ if legal.check => Check,
        _ => Call,
    }
}

#[test]
fn fuzz_20000_random_legal_hands() {
    let mut dice = Rng::new(0xbead);
    for round in 0..20_000 {
        let players = 2 + dice.below(5) as usize;
        let mut of = [0; SEATS];
        let mut seated = 0;
        while seated < players {
            let seat = dice.below(6) as usize;
            if of[seat] == 0 {
                // Some can't even cover a blind.
                of[seat] = 1 + if dice.below(4) == 0 { dice.below(60) } else { dice.below(2000) };
                seated += 1;
            }
        }
        let button = loop {
            let seat = dice.below(6) as usize;
            if of[seat] > 0 {
                break seat;
            }
        };
        let total: u32 = of.iter().sum();
        let blinds = BLINDS[dice.below(8) as usize];
        let mut hand = Hand::deal(&of, button, blinds, deck(&mut dice)).unwrap();
        let mut steps = 0;
        while !hand.is_over() {
            let chips: u32 =
                (0..SEATS).map(|i| hand.seat(i).unwrap()).map(|s| s.stack + s.committed).sum();
            assert_eq!(chips, total, "hand {round}");
            let in_pots: u32 = hand.pots().iter().map(|p| p.amount).sum();
            let put_in: u32 = (0..SEATS).map(|i| hand.seat(i).unwrap().committed).sum();
            assert_eq!(in_pots, put_in, "hand {round}");
            match hand.turn() {
                Some(seat) => {
                    let legal = hand.legal(seat);
                    assert!(legal.check != legal.call.is_some(), "hand {round}");
                    let mv = any_move(legal, &mut dice);
                    assert_eq!(hand.play(seat, mv), Ok(()), "hand {round}: {mv:?} of {legal:?}");
                }
                None => assert!(hand.next_street(), "hand {round}"),
            }
            steps += 1;
            assert!(steps < 500, "hand {round} never ends");
        }
        let end = hand.finish().unwrap();
        assert_eq!(end.stacks.iter().sum::<u32>(), total, "hand {round}");
        for pot in &end.pots {
            assert!(!pot.winners.is_empty() && pot.winners.iter().all(|&w| pot.eligible[w]));
        }
    }
}

use super::{hand::any_move, rank::cards};
use crate::{
    buddy::Temper,
    holdem::{Deck, Game, Kind, Move, Rng, Who, BLINDS, LATE_HANDS, SEATS, START},
};

fn who(n: usize) -> Who {
    Who { key: format!("k{n}"), real: true, temper: Temper::ALL[n % 5], skill: 1 }
}

fn game(seats: &[usize], button: usize) -> Game {
    Game::new(std::array::from_fn(|i| seats.contains(&i).then(|| who(i))), button).unwrap()
}

fn deck(dice: &mut Rng) -> Deck {
    Deck::shuffled(&mut |n| Some(dice.below(n))).unwrap()
}

/// Deal the next hand with these cards.
fn next(game: &mut Game, holes: &[(usize, &str)], board: &str) {
    assert!(game.next_hand(deck(&mut Rng::new(3))));
    let holes: Vec<_> =
        holes.iter().map(|&(s, h)| (s, cards(h).try_into().unwrap())).collect();
    game.hand_mut().unwrap().rig(&holes, &cards(board));
}

/// Everyone in `shove` goes all-in or calls, the rest fold; then settle.
fn run(game: &mut Game, shove: &[usize]) {
    loop {
        let hand = game.hand_mut().unwrap();
        if hand.is_over() {
            break;
        }
        let Some(seat) = hand.turn() else {
            assert!(hand.next_street());
            continue;
        };
        let legal = hand.legal(seat);
        let mv = match legal.raise {
            _ if !shove.contains(&seat) => Move::Fold,
            Some((_, all)) => Move::Raise { to: all },
            None if legal.check => Move::Check,
            None => Move::Call,
        };
        game.play(seat, mv).unwrap();
    }
    assert!(game.settle());
    assert!(!game.settle());
}

const DRY: &str = "2s 7f 9m Jt 3s";

fn places(game: &Game) -> Vec<(usize, u32)> {
    game.result().unwrap().iter().map(|f| (f.seat, f.place)).collect()
}

#[test]
fn three_seats_to_two_the_blinds_and_button_are_right_in_the_next_hand() {
    let mut game = game(&[0, 1, 2], 0);
    // Seat 2, the big blind, busts.
    next(&mut game, &[(0, "As Af"), (2, "4s 5f")], DRY);
    run(&mut game, &[0, 2]);
    assert_eq!(game.out(), [2]);
    assert_eq!(game.knockouts(), [(0, 2)]);
    next(&mut game, &[], DRY);
    let hand = game.hand().unwrap();
    assert_eq!((hand.button(), hand.small_blind(), hand.big_blind()), (1, 1, 0));
}

#[test]
fn the_button_skips_busted_seats_also_when_the_button_itself_busts() {
    let mut game = game(&[0, 2, 3, 5], 0);
    next(&mut game, &[(0, "4s 5f"), (2, "As Af")], DRY);
    run(&mut game, &[0, 2]);
    assert_eq!(game.out(), [0]);
    next(&mut game, &[], DRY);
    assert_eq!(game.button(), 2);
    let hand = game.hand().unwrap();
    assert_eq!((hand.small_blind(), hand.big_blind()), (3, 5));
    run(&mut game, &[]);
    next(&mut game, &[], DRY);
    assert_eq!(game.button(), 3);
}

#[test]
fn same_hand_busts_place_by_starting_stack_then_left_of_the_button() {
    // Equal stacks: nearest left of the button (seat 1) places higher.
    let mut level = game(&[0, 1, 2], 0);
    next(&mut level, &[(0, "As Af"), (1, "4s 5f"), (2, "4m 5t")], DRY);
    run(&mut level, &[0, 1, 2]);
    assert!(level.over());
    assert_eq!(places(&level), [(0, 1), (1, 2), (2, 3)]);
    assert_eq!(level.result().unwrap()[0].knocked, [2, 1]);

    // The bigger stack at the start of the hand places higher.
    let mut game = game(&[0, 1, 2], 0);
    next(&mut game, &[], DRY);
    run(&mut game, &[]);
    assert_eq!(game.stacks()[..3], [1000, 990, 1010]);
    // The biggest stack wins; 0 and 1 bust together.
    next(&mut game, &[(0, "4s 5f"), (1, "4m 5t"), (2, "As Af")], DRY);
    run(&mut game, &[0, 1, 2]);
    assert_eq!(game.out(), [1, 0]);
    assert_eq!(places(&game), [(2, 1), (0, 2), (1, 3)]);
}

#[test]
fn a_late_seat_takes_an_unused_seat_from_the_next_hand() {
    let mut game = game(&[0, 1], 0);
    assert_eq!(game.late_seat(who(0)), None, "one entry each");
    next(&mut game, &[(0, "4s 5f"), (1, "As Af")], DRY);
    assert_eq!(game.late_seat(who(2)), Some(2));
    assert!(!game.hand().unwrap().seat(2).unwrap().in_hand);
    run(&mut game, &[0, 1]);
    // Seat 0 is out, but the newcomer keeps the game going.
    assert!(!game.over());
    assert_eq!(game.late_seat(who(0)), None, "no re-entry");
    next(&mut game, &[(1, "As Af"), (2, "4s 5f")], DRY);
    assert!(game.hand().unwrap().seat(2).unwrap().in_hand);
    assert_eq!(game.stacks().iter().sum::<u32>(), 3 * START);
    // A buddy may be anyone's, and a swap keeps the stack.
    let buddy = Who { real: false, ..who(1) };
    assert_eq!(game.late_seat(buddy), Some(3));
    assert!(!game.swap(3, who(1)));
    assert!(!game.swap(4, who(4)));
    assert!(game.swap(3, who(4)));
    assert_eq!((game.stacks()[3], game.entrants()), (START, 4));
    run(&mut game, &[1, 2]);
    // Never dealt in.
    game.end_by_stack();
    let result = game.result().unwrap();
    assert!(!result.iter().find(|f| f.seat == 3).unwrap().dealt);
    assert_eq!(result.iter().map(|f| f.place).collect::<Vec<_>>(), [1, 2, 3, 4]);
}

#[test]
fn late_seats_close_after_the_twelfth_hand_and_blinds_rise_every_six() {
    let mut game = game(&[0, 1, 2], 0);
    for hand in 1..=LATE_HANDS + 1 {
        next(&mut game, &[], DRY);
        assert_eq!(game.blinds(), BLINDS[((hand - 1) / 6) as usize]);
        assert!(!game.next_hand(deck(&mut Rng::new(1))), "not settled yet");
        run(&mut game, &[]);
    }
    assert_eq!(game.late_seat(who(3)), None);
}

#[test]
fn ending_by_stack_calls_off_a_hand_in_play() {
    let mut game = game(&[0, 1, 2], 0);
    next(&mut game, &[], DRY);
    game.play(0, Move::Raise { to: 500 }).unwrap();
    assert!(game.result().is_none());
    game.end_by_stack();
    assert!(game.over() && game.hand().is_none());
    assert_eq!(game.stacks().iter().sum::<u32>(), 3 * START);
    // All level: nearest left of the button first.
    assert_eq!(places(&game), [(1, 1), (2, 2), (0, 3)]);
    assert!(!game.next_hand(deck(&mut Rng::new(1))));
    assert_eq!(game.late_seat(who(3)), None);
}

#[test]
fn a_game_needs_two_seats_and_shell_buy_ins_are_fixed() {
    assert!(Game::new(std::array::from_fn(|i| (i == 0).then(|| who(i))), 0).is_none());
    assert!([Kind::Chips, Kind::Shells(25), Kind::Shells(50), Kind::Shells(100)]
        .iter()
        .all(|k| k.allowed()));
    assert!(!Kind::Shells(30).allowed() && !Kind::Shells(0).allowed());
}

#[test]
fn fuzz_300_whole_games() {
    for seed in 0..300u64 {
        let mut dice = Rng::new(seed);
        let players = 2 + dice.below(5) as usize;
        let seats: Vec<usize> = (0..players).collect();
        let mut game = game(&seats, dice.below(6) as usize);
        let mut hands = 0;
        while !game.over() {
            assert!(game.next_hand(deck(&mut dice)), "game {seed}");
            if dice.below(8) == 0 {
                game.late_seat(who(6 + hands));
            }
            while !game.hand().unwrap().is_over() {
                let hand = game.hand_mut().unwrap();
                match hand.turn() {
                    Some(seat) => {
                        let mv = any_move(hand.legal(seat), &mut dice);
                        assert_eq!(game.play(seat, mv), Ok(()), "game {seed}");
                    }
                    None => assert!(hand.next_street(), "game {seed}"),
                }
            }
            assert!(game.settle());
            assert_eq!(game.stacks().iter().sum::<u32>(), START * game.entrants(), "game {seed}");
            hands += 1;
            assert!(hands < 1000, "game {seed} never ends");
        }
        let result = game.result().unwrap();
        let places: Vec<u32> = result.iter().map(|f| f.place).collect();
        assert_eq!(places, (1..=game.entrants()).collect::<Vec<_>>(), "game {seed}");
        let mut seats: Vec<usize> = result.iter().map(|f| f.seat).collect();
        seats.sort_unstable();
        seats.dedup();
        assert_eq!(seats.len(), result.len());
        assert_eq!(game.stacks()[result[0].seat], START * game.entrants());
        assert_eq!(game.knockouts().len(), result.len() - 1);
        assert!(result.len() <= SEATS);
    }
}

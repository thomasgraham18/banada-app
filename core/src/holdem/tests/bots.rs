use std::time::Instant;

use crate::{
    buddy::Temper,
    holdem::{
        advice,
        bots::{checked, think, Reasoned},
        mine, table, Deck, Game, Legal, Move, Rng, Shown, Style, Who, REGULARS, SEATS,
    },
};

fn deck(dice: &mut Rng) -> Deck {
    Deck::shuffled(&mut |n| Some(dice.below(n))).unwrap()
}

fn who(temper: Temper, skill: u8, n: usize) -> Who {
    Who { key: format!("bot{n}"), real: false, temper, skill }
}

/// Play a whole game of buddies, telling `see` of every thought.
fn play(
    seats: [Option<Who>; SEATS],
    seed: u64,
    see: &mut impl FnMut(usize, &Style, &Reasoned, Legal, bool),
) -> Game {
    let mut cards = Rng::new(seed);
    let mut dice = Rng::new(seed ^ 0x5eed);
    let button = cards.below(SEATS as u32) as usize;
    let mut game = Game::new(seats, button).unwrap();
    while !game.over() {
        assert!(game.hand_no() < 1000, "the game doesn't end");
        assert!(game.next_hand(deck(&mut cards)));
        loop {
            let hand = game.hand().unwrap();
            if hand.is_over() {
                break;
            }
            let Some(seat) = hand.turn() else {
                assert!(game.hand_mut().unwrap().next_street());
                continue;
            };
            let view = table(hand, game.hand_no(), &Shown::of(hand, [0; SEATS]));
            let own = mine(hand, seat);
            let style = Style::of(game.who(seat).unwrap());
            let raised = view.board.is_empty() && view.bet > view.blinds.1;
            let thought = think(&view, &own, &style, &mut dice);
            see(seat, &style, &thought, own.legal.unwrap(), raised);
            // Refused would be an illegal move.
            game.play(seat, thought.thought.play).unwrap();
        }
        assert!(game.settle());
    }
    game
}

/// `one` for each seed under `games`, on four threads (debug builds are slow).
/// The results come in the same order every time.
fn spread<T: Send>(games: u64, one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    std::thread::scope(|s| {
        let one = &one;
        let parts: Vec<_> = (0..4)
            .map(|n| s.spawn(move || (n..games).step_by(4).map(one).collect::<Vec<_>>()))
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    })
}

fn regulars(seed: u64) -> [Option<Who>; SEATS] {
    let players = 2 + (seed % 5) as usize;
    std::array::from_fn(|i| (i < players).then(|| REGULARS[(i + seed as usize) % 8].who()))
}

#[test]
fn the_same_seed_gives_the_same_game() {
    let run = |seed| {
        let mut moves = Vec::new();
        let game = play(regulars(4), seed, &mut |seat, _, t, _, _| {
            moves.push((seat, t.thought));
        });
        (moves, game.result().unwrap())
    };
    assert_eq!(run(42), run(42));
    assert_ne!(run(42).0, run(43).0);
}

#[test]
fn no_illegal_move_in_300_games() {
    spread(300, |seed| {
        let game = play(regulars(seed), seed, &mut |_, _, t, legal, _| {
            assert_eq!(checked(legal, t.thought.play), t.thought.play);
        });
        assert_eq!(game.stacks().iter().sum::<u32>(), 1000 * game.entrants());
    });
}

#[test]
fn a_move_that_is_not_allowed_becomes_check_or_fold() {
    let free = Legal { check: true, call: None, raise: Some((40, 100)) };
    let owing = Legal { check: false, call: Some(20), raise: None };
    for mv in [Move::Call, Move::Fold, Move::Raise { to: 101 }] {
        assert_eq!(checked(free, mv), Move::Check);
    }
    for mv in [Move::Check, Move::Raise { to: 60 }] {
        assert_eq!(checked(owing, mv), Move::Fold);
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Seen {
    preflop: u32,
    entered: u32,
    raised: u32,
    folded_to_raise: u32,
    chances: u32,
    bluffs: u32,
    put_in: u32,
    strong: u32,
    tells: u32,
    truths: u32,
}

impl std::ops::Add for Seen {
    type Output = Seen;

    fn add(self, o: Seen) -> Seen {
        Seen {
            preflop: self.preflop + o.preflop,
            entered: self.entered + o.entered,
            raised: self.raised + o.raised,
            folded_to_raise: self.folded_to_raise + o.folded_to_raise,
            chances: self.chances + o.chances,
            bluffs: self.bluffs + o.bluffs,
            put_in: self.put_in + o.put_in,
            strong: self.strong + o.strong,
            tells: self.tells + o.tells,
            truths: self.truths + o.truths,
        }
    }
}

/// Each temper over many tables, one of each at them.
fn habits() -> [Seen; 5] {
    let tables = spread(600, |seed| {
        let mut seen = [Seen::default(); 5];
        let seats = std::array::from_fn(|i| {
            (i < 5).then(|| {
                let temper = Temper::ALL[(i + seed as usize) % 5];
                who(temper, (seed / 5 % 4) as u8, seed as usize * 8 + i)
            })
        });
        // Preflop: a seat's first move of a hand is told apart by the board.
        play(seats, seed, &mut |_, style, t, legal, raised| {
            let s = &mut seen[style.temper as usize];
            let chips = matches!(t.thought.play, Move::Call | Move::Raise { .. });
            if raised {
                s.raised += 1;
                s.folded_to_raise += u32::from(t.thought.play == Move::Fold);
            } else if legal.call.is_some() || legal.raise.is_some() {
                s.preflop += 1;
                s.entered += u32::from(chips);
            }
            if legal.raise.is_some() {
                s.chances += 1;
                s.bluffs += u32::from(t.bluff);
            }
            if chips {
                s.put_in += 1;
                s.strong += u32::from(t.strength > 500);
            }
            if let Some(gesture) = t.thought.tell {
                let (own, means_strong) = style.tell();
                assert!(gesture == own && chips);
                s.tells += 1;
                s.truths += u32::from((t.strength > 500) == means_strong);
            }
        });
        seen
    });
    tables.into_iter().fold([Seen::default(); 5], |a, b| std::array::from_fn(|i| a[i] + b[i]))
}

#[test]
fn every_temper_plays_like_itself_and_its_tell_is_mostly_true() {
    let seen = habits();
    let share = |a: u32, b: u32| a * 1000 / b.max(1);
    for (temper, s) in Temper::ALL.iter().zip(seen) {
        println!(
            "{temper:?}: enters {} folds to a raise {} bluffs {} strong {} tells {} true {}",
            share(s.entered, s.preflop),
            share(s.folded_to_raise, s.raised),
            share(s.bluffs, s.chances),
            share(s.strong, s.put_in),
            s.tells,
            share(s.truths, s.tells),
        );
    }
    for (temper, s) in Temper::ALL.iter().zip(seen) {
        assert!(s.tells > 100, "{temper:?}");
        assert!((600..=800).contains(&share(s.truths, s.tells)), "{temper:?}: {s:?}");
    }
    let of = |t: Temper| seen[t as usize];
    for t in Temper::ALL.iter().copied() {
        let s = of(t);
        if t != Temper::Sleepy {
            let least = of(Temper::Sleepy);
            assert!(share(least.entered, least.preflop) < share(s.entered, s.preflop), "{t:?}");
        }
        if t != Temper::Nosy {
            let least = of(Temper::Nosy);
            let folds = share(least.folded_to_raise, least.raised);
            assert!(folds < share(s.folded_to_raise, s.raised), "{t:?}");
        }
        if t != Temper::Brave {
            let most = of(Temper::Brave);
            assert!(share(most.bluffs, most.chances) > share(s.bluffs, s.chances), "{t:?}");
        }
    }
}

#[test]
#[ignore = "2,000 games: run with --release -- --ignored"]
fn skill_three_beats_skill_none() {
    let wins = spread(2000, |seed| {
        let seats: [Option<Who>; SEATS] = std::array::from_fn(|i| {
            // The same tempers on both sides.
            let temper = Temper::ALL[(i / 2 + seed as usize) % 5];
            let skill = if (i + seed as usize).is_multiple_of(2) { 3 } else { 0 };
            Some(who(temper, skill, i))
        });
        let game = play(seats, seed, &mut |_, _, _, _, _| {});
        u32::from(game.result().unwrap()[0].who.skill == 3)
    });
    let won: u32 = wins.into_iter().sum();
    println!("skill 3 won {won} of 2000");
    assert!(won > 1100, "{won}");
}

/// The budget is for a release build: `cargo test --release`.
#[test]
fn a_decision_is_quick() {
    let mut cards = Rng::new(2);
    let mut game = Game::new(std::array::from_fn(|i| Some(REGULARS[i].who())), 0).unwrap();
    assert!(game.next_hand(deck(&mut cards)));
    let hand = game.hand_mut().unwrap();
    // The dearest case: the flop, with three or more opponents.
    while let Some(seat) = hand.turn() {
        let mv = if hand.legal(seat).check { Move::Check } else { Move::Call };
        hand.play(seat, mv).unwrap();
    }
    assert!(hand.next_street());
    let seat = hand.turn().unwrap();
    let view = table(hand, 1, &Shown::default());
    let own = mine(hand, seat);
    let style = Style::of(game.who(seat).unwrap());
    let mut dice = Rng::new(1);
    let start = Instant::now();
    for _ in 0..200 {
        std::hint::black_box(think(&view, &own, &style, &mut dice));
    }
    let each = start.elapsed() / 200;
    println!("one decision: {each:?}");
    let limit = if cfg!(debug_assertions) { 100 } else { 3 };
    assert!(each.as_millis() < limit, "{each:?}");
}

#[test]
fn what_would_you_do_answers_in_character_with_a_legal_move() {
    let mut cards = Rng::new(8);
    let mut game = Game::new(std::array::from_fn(|i| Some(REGULARS[i].who())), 0).unwrap();
    assert!(game.next_hand(deck(&mut cards)));
    let hand = game.hand().unwrap();
    let seat = hand.turn().unwrap();
    let view = table(hand, 1, &Shown::default());
    let own = mine(hand, seat);
    let lines: Vec<&str> = Temper::ALL
        .iter()
        .map(|&t| {
            let said = advice(&view, &own, &Style::new(t, 2, "me"), &mut Rng::new(1));
            assert_eq!(checked(own.legal.unwrap(), said.play), said.play);
            said.line
        })
        .collect();
    assert!(lines.iter().all(|l| !l.is_empty() && lines.iter().filter(|m| *m == l).count() == 1));
}

#[test]
fn the_regulars_are_eight_and_stay_who_they_are() {
    for (n, regular) in REGULARS.iter().enumerate() {
        assert_eq!(regular.key, format!("regular:{n}"));
        assert!(!regular.name.is_empty() && regular.skill <= 3);
        assert_ne!(regular.glow, regular.accent);
        assert_eq!(REGULARS.iter().filter(|r| r.name == regular.name).count(), 1);
    }
    for temper in Temper::ALL {
        assert!(REGULARS.iter().any(|r| r.temper == *temper));
    }
}

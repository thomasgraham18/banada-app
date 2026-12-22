use serde_json::json;

use super::*;
use crate::rooms::{kind, Room};

/// Dice that come out the same every time (splitmix64).
fn seeded(mut state: u64) -> impl FnMut(u32) -> u32 {
    move |n| {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % u64::from(n.max(1))) as u32
    }
}

const EVERY: [Play; 9] = [Play::Deal(10), Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Insure, Play::Decline, Play::EvenMoney, Play::Surrender];

fn state(game: &Igloo21) -> String {
    serde_json::to_string(game).unwrap()
}

/// One step: a waited-on seat takes any move it may, or the clock deals.
fn step(game: &mut Igloo21, pick: &mut Dice, dice: &mut Dice) {
    match game.turn().first() {
        Some(&seat) => {
            let may: Vec<Play> = EVERY.into_iter().filter(|&p| game.spots[seat].may(p)).collect();
            let play = may[pick(may.len() as u32) as usize];
            assert!(Rules::play(game, seat, play, 0, dice));
        }
        None => {
            let due = game.next_due().expect("a pause, or it is over");
            game.tick(due - 1, dice);
            assert_eq!(game.next_due(), Some(due), "not before its time");
            game.tick(due, dice);
        }
    }
}

#[test]
fn every_table_ends_after_ten_rounds() {
    for seats in 2..=5 {
        for seed in 0..40 {
            let (mut dice, mut pick) = (seeded(seed), seeded(seed + 1000));
            let mut game = Igloo21::new(seats, &Value::Null, 0, &mut dice);
            let mut steps = 0;
            while game.winners().is_none() {
                step(&mut game, &mut pick, &mut dice);
                steps += 1;
                assert!(steps < 2000);
            }
            assert_eq!(game.round, ROUNDS);
            assert_eq!((game.turn(), game.next_due(), Rules::view(&game, None).phase), (vec![], None, Phase::Over));
            let places = game.places(seats);
            assert_eq!(places.iter().map(Vec::len).sum::<usize>(), seats);
            assert_eq!(game.winners().unwrap(), places[0]);
            assert!(places.windows(2).all(|w| game.score[w[0][0]] > game.score[w[1][0]]));
        }
    }
}

/// Every step taken on a game that was just read back from disk.
#[test]
fn a_saved_game_goes_on_the_same() {
    for seed in 0..10 {
        let (mut a, mut b) = (seeded(seed), seeded(seed));
        let (mut pa, mut pb) = (seeded(seed + 9), seeded(seed + 9));
        let mut kept = Igloo21::new(3, &Value::Null, 0, &mut a);
        let mut loaded = Igloo21::new(3, &Value::Null, 0, &mut b);
        while kept.winners().is_none() {
            loaded = serde_json::from_str(&state(&loaded)).unwrap();
            step(&mut kept, &mut pa, &mut a);
            step(&mut loaded, &mut pb, &mut b);
            assert!(state(&kept) == state(&loaded));
        }
    }
}

/// Seats with these cards against the Walrus's, the round about to be picked.
/// `asks`: it shows an ace and hasn't looked.
fn set(dealer: [u8; 2], hands: &[[u8; 2]]) -> Igloo21 {
    // By rank: 1 is an ace, 13 a king.
    let mut game = Igloo21::new(hands.len(), &Value::Null, 0, &mut seeded(1));
    (game.round, game.next, game.score) = (1, None, vec![0; hands.len()]);
    for (spot, hand) in game.spots.iter_mut().zip(hands) {
        *spot = Spot { staked: BET, ..Spot::default() };
        rules::set_up(spot, Stake::Shells(BET), &dealer.map(|r| r - 1), &[&hand.map(|r| r - 1)]);
    }
    game
}

/// Give seat 0 a shoe whose next cards have these values.
fn rig(game: &mut Igloo21, next: &[u32]) {
    let found = (1..).map(Table::shuffled).find(|t| {
        let mut t = t.clone();
        next.iter().all(|v| t.draw().value() == *v)
    });
    game.shoe = found.unwrap();
}

fn all(game: &mut Igloo21, plays: &[Play]) {
    for (seat, play) in plays.iter().enumerate() {
        assert!(Rules::play(game, seat, *play, 0, &mut seeded(0)), "{seat} {play:?}");
    }
}

#[test]
fn scores_are_half_bets_of_what_was_won_and_lost() {
    use Play::{Stand, Surrender};
    // Against 18: a win, a push, a loss, a blackjack, a surrender.
    let mut game = set([10, 8], &[[10, 9], [10, 8], [10, 7], [1, 13], [10, 6]]);
    all(&mut game, &[Stand, Stand, Stand, Stand, Surrender]);
    assert_eq!(game.score, [2, 0, -2, 3, -1]);
    assert_eq!(game.places(5), [vec![3], vec![0], vec![1], vec![4], vec![2]]);
    let view = Rules::view(&game, Some(0));
    assert_eq!((view.phase, view.seats[3].last, view.walrus.len()), (Phase::Looking, Some(3), 2));

    // Doubled, won and lost: 11 draws a ten, or a two.
    for (card, want) in [(10, 4), (2, -4)] {
        let mut game = set([10, 8], &[[5, 6]]);
        rig(&mut game, &[card]);
        all(&mut game, &[Play::Double]);
        assert_eq!(game.score, [want]);
    }

    // Split eights: one makes 18 and pushes, the other 19 and wins.
    let mut game = set([10, 8], &[[8, 8]]);
    rig(&mut game, &[10, 1]);
    for play in [Play::Split, Stand, Stand] {
        all(&mut game, &[play]);
    }
    assert_eq!(game.score, [2]);
}

#[test]
fn insurance_and_even_money() {
    for (hole, insured, plain) in [(13, 0, -2), (7, -1, 0)] {
        let mut game = set([1, hole], &[[10, 8], [10, 8]]);
        for spot in &mut game.spots {
            spot.table.round.as_mut().unwrap().asks = true;
        }
        all(&mut game, &[Play::Insure, Play::Decline]);
        // Without a blackjack under the ace the hand goes on: stand on 18.
        while let Some(&seat) = game.turn().first() {
            assert!(Rules::play(&mut game, seat, Play::Stand, 0, &mut seeded(0)));
        }
        // Against 18 it is a push; the insurance is lost.
        assert_eq!(game.score, [insured, plain], "{hole}");
    }
    let mut game = set([1, 13], &[[1, 13]]);
    game.spots[0].table.round.as_mut().unwrap().asks = true;
    all(&mut game, &[Play::EvenMoney]);
    assert_eq!(game.score, [2]);
}

#[test]
fn ties_share_a_place() {
    let mut game = set([10, 8], &[[10, 9], [10, 7], [10, 9], [10, 7]]);
    all(&mut game, &[Play::Stand; 4]);
    assert_eq!(game.places(4), [vec![0, 2], vec![1, 3]]);
    game.round = ROUNDS;
    assert_eq!(game.winners(), Some(vec![0, 2]));
}

#[test]
fn the_view_keeps_what_is_hidden() {
    for seed in 0..20 {
        let (mut dice, mut pick) = (seeded(seed), seeded(seed + 5));
        let mut game = Igloo21::new(3, &Value::Null, 0, &mut dice);
        while game.winners().is_none() {
            let view = serde_json::to_value(Rules::view(&game, Some(0))).unwrap();
            let text = view.to_string();
            assert!(["seed", "gone", "shoe", "staked", "picks"].iter().all(|k| !text.contains(k)), "{text}");
            assert!(!text.contains(&json!(game.spots[0].table).get("seed").unwrap().to_string()));
            let shown = Rules::view(&game, None);
            if game.playing() {
                assert_eq!(shown.walrus.len(), 1, "the hidden card is not there early");
                assert!(shown.seats.iter().all(|s| s.last.is_none()));
                // No outcome that says what the Walrus has.
                assert!(shown.seats.iter().flat_map(|s| &s.hands).all(|h| !matches!(h.outcome, Some(Outcome::Win | Outcome::Lose | Outcome::Push | Outcome::Blackjack))));
            }
            // Whatever a seat picks, the others see only that it has.
            if let [seat, _, ..] = game.turn()[..] {
                let seen: Vec<View> = EVERY
                    .into_iter()
                    .filter(|&p| game.spots[seat].may(p))
                    .map(|p| {
                        let mut copy: Igloo21 = serde_json::from_str(&state(&game)).unwrap();
                        assert!(Rules::play(&mut copy, seat, p, 0, &mut seeded(0)));
                        Rules::view(&copy, None)
                    })
                    .collect();
                assert!(seen[0].seats[seat].picked);
                assert!(seen.windows(2).all(|w| w[0] == w[1]));
            }
            step(&mut game, &mut pick, &mut dice);
        }
    }
}

#[test]
fn refused_moves_change_nothing() {
    for seed in 0..10 {
        let (mut dice, mut pick) = (seeded(seed), seeded(seed + 3));
        let mut game = Igloo21::new(3, &Value::Null, 0, &mut dice);
        loop {
            let before = state(&game);
            let turn = game.turn();
            for seat in 0..5 {
                for play in EVERY {
                    if !turn.contains(&seat) || !game.spots[seat].may(play) {
                        assert!(!Rules::play(&mut game, seat, play, 0, &mut dice), "{seat} {play:?}");
                    }
                }
            }
            assert!(before == state(&game));
            if game.winners().is_some() {
                break;
            }
            step(&mut game, &mut pick, &mut dice);
        }
    }
}

#[test]
fn a_room_of_absent_friends_plays_to_the_end() {
    let kind = kind(NightGame::Igloo21).unwrap();
    assert_eq!((kind.pot, kind.min, kind.max), (Pot::Only, 2, 5));
    let mut dice = seeded(4);
    let mut room = Room::open(1, kind, "a", vec![], Value::Null, 0);
    assert!(room.sit("b", 0));
    assert!(room.start("a", &[], 0, 0, &mut dice));
    let mut ticks = 0;
    while !room.over() {
        let due = room.next_due().unwrap();
        assert!(room.tick(due, &mut dice));
        ticks += 1;
        assert!(ticks < 500);
    }
    assert!(ticks > 9);
}

#[test]
fn a_lone_picker_gets_a_fresh_clock_each_beat() {
    let kind = kind(NightGame::Igloo21).unwrap();
    let full = u64::from(PICK_SECS) * 1000;
    // A deal where `b` gives up, and `a` hits and is asked again.
    let found = (0..200).find_map(|seed| {
        let mut dice = seeded(seed);
        let mut room = Room::open(1, kind, "a", vec![], Value::Null, 0);
        assert!(room.sit("b", 0) && room.start("a", &[], 0, 0, &mut dice));
        let done = room.play("b", &json!("surrender"), 5_000, &mut dice) && room.play("a", &json!("hit"), 10_000, &mut dice);
        (done && room.shown("a", 10_000).turn == [0]).then_some(room)
    });
    // Ten seconds after the deal's clock began, `a` has the whole time again.
    assert_eq!(found.unwrap().shown("a", 10_000).left_ms, Some(full));
}

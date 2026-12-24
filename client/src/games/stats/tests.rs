use banada_core::{
    blackjack::{self as rules, Card},
    holdem::{Move, Spot, Street},
    rooms::SeatView,
    stats::Results,
    table::Chair,
};
use serde_json::{json, Value};

use super::*;
use crate::games::holdem::{self as poker, Pal, Solo};

/// Saved and read back, as after a restart.
fn restarted(save: &IglooSave) -> IglooSave {
    serde_json::from_slice(&serde_json::to_vec(save).unwrap()).unwrap()
}

#[test]
fn a_solo_round_counts_when_it_ends_and_only_then() {
    let mut save = IglooSave {
        shells: 100u32.into(),
        ..IglooSave::default()
    };
    rules::set_up(&mut save, Stake::Shells(25), &[9, 6], &[&[9, 7]]);
    let before = save.table.clone();
    solo21(&mut save, &before);
    assert_eq!(save.stats, Stats::default());
    rules::stand(&mut save);
    solo21(&mut save, &before);
    assert!(save.stats.since > 0);
    assert_eq!(
        (
            save.stats.twentyone.solo.rounds,
            save.stats.twentyone.solo.put.up_to_u32()
        ),
        (1, 25)
    );
    // A press that changes nothing, also after a restart.
    let mut again = restarted(&save);
    let table = again.table.clone();
    rules::hit(&mut again);
    solo21(&mut again, &table);
    assert_eq!(again, save);
}

/// Each place's round counts once, when the last place is finished, and not before.
#[test]
fn several_places_count_when_the_table_is_over() {
    let mut save = IglooSave {
        shells: 100u32.into(),
        ..IglooSave::default()
    };
    rules::set_up(&mut save, Stake::Shells(10), &[9, 6], &[&[9, 8]]);
    let second = save.table.round.clone().unwrap();
    rules::set_up(&mut save, Stake::Shells(25), &[9, 6], &[&[9, 7]]);
    save.table.beside.push(second);
    let before = save.table.clone();
    rules::stand(&mut save);
    solo21(&mut save, &before);
    assert_eq!(
        (save.stats.clone(), save.today.table_played),
        (Stats::default(), false),
        "the first is done, the table isn't"
    );
    let before = save.table.clone();
    rules::stand(&mut save);
    solo21(&mut save, &before);
    let solo = &save.stats.twentyone.solo;
    assert_eq!((solo.rounds, solo.hands, solo.put.up_to_u32()), (2, 2, 35));
    let net = |won: bool| {
        if won {
            save.today.table_won
        } else {
            save.today.table_lost
        }
    };
    let gains: Vec<i64> = save.table.rounds().map(|r| r.gain().shells).collect();
    let of = |won: bool| {
        gains
            .iter()
            .filter(|g| (**g > 0) == won)
            .map(|g| g.unsigned_abs())
            .sum::<u64>()
    };
    assert_eq!(
        (net(true), net(false)),
        (
            in_shells(of(true), save.table_unit),
            in_shells(of(false), save.table_unit)
        )
    );
    // Once only, also after a restart and another press.
    let mut again = restarted(&save);
    let table = again.table.clone();
    rules::stand(&mut again);
    solo21(&mut again, &table);
    assert_eq!(again, save);
}

fn round(mine: [u8; 2]) -> Round {
    let mut save = IglooSave {
        shells: 100u32.into(),
        ..IglooSave::default()
    };
    rules::set_up(&mut save, Stake::Shells(10), &[9, 6], &[&mine]);
    rules::stand(&mut save);
    save.table.round.unwrap()
}

#[test]
fn each_hand_of_the_day_once() {
    let played = |mine| hands::Played {
        round: round(mine),
        moves: Vec::new(),
        gain: 0,
    };
    let mut answer = hands::Answer {
        day: 20,
        past: vec![played([9, 7])],
        ..hands::Answer::default()
    };
    let mut save = IglooSave::default();
    daily(&mut save, &answer);
    daily(&mut save, &answer);
    let mut save = restarted(&save);
    assert!(!daily_due(&save, &answer));
    // Two new ones at once are caught up.
    answer.past.extend([played([9, 8]), played([9, 9])]);
    daily(&mut save, &answer);
    assert_eq!(save.stats.twentyone.daily.rounds, 3);
    // A new day starts over; yesterday's doesn't come back.
    answer = hands::Answer {
        day: 21,
        past: vec![played([9, 7])],
        ..hands::Answer::default()
    };
    daily(&mut save, &answer);
    answer.day = 20;
    daily(&mut save, &answer);
    assert_eq!(
        (
            save.stats.twentyone.daily.rounds,
            save.stats.twentyone.daily.put.up_to_u32()
        ),
        (4, 0)
    );
}

#[test]
fn the_friends_table_counts_my_chair_once_a_round() {
    let chair = Chair {
        key: "a".into(),
        you: true,
        past_bet: 10,
        hands: round([9, 7]).hands,
        ..Chair::default()
    };
    let mut answer = Answer {
        over: true,
        round: 500,
        me: Some(0),
        seats: vec![chair],
        walrus: vec![Card(9), Card(6)],
        ..Answer::default()
    };
    let held = Some(Held {
        round: 7,
        shells: 10,
        unit: Default::default(),
    });
    let mut save = IglooSave::default();
    // Not bet from this PC, or the bet is on the coming round.
    friends21(&mut save, &answer, None);
    friends21(
        &mut save,
        &answer,
        Some(Held {
            round: 500,
            shells: 10,
            unit: Default::default(),
        }),
    );
    assert_eq!(save.stats, Stats::default());
    friends21(&mut save, &answer, held);
    friends21(&mut save, &answer, held);
    let mut save = restarted(&save);
    friends21(&mut save, &answer, held);
    let t = &save.stats.twentyone.friends;
    assert_eq!((t.rounds, t.put.up_to_u32()), (1, 10), "from the chair");
    // The site's own sums, when they are at hand.
    answer.round = 501;
    answer.owed = vec![Settled {
        round: 7,
        staked: 40,
        back: 70,
        bonus: false,
        at: 0,
    }];
    friends21(&mut save, &answer, held);
    let t = &save.stats.twentyone.friends;
    assert_eq!((t.rounds, t.put.up_to_u32()), (2, 50));
    // For fun: hands, no shells.
    (answer.round, answer.owed, answer.seats[0].fun) = (502, Vec::new(), true);
    friends21(
        &mut save,
        &answer,
        Some(Held {
            round: 8,
            shells: 0,
            unit: Default::default(),
        }),
    );
    assert_eq!(
        (
            save.stats.twentyone.friends.rounds,
            save.stats.twentyone.friends.put.up_to_u32()
        ),
        (3, 50)
    );
}

fn shown(id: u64, game: NightGame, view: Value) -> RoomView {
    RoomView {
        id,
        game,
        seats: vec![
            SeatView {
                key: "me".into(),
                buddy: false,
                away: false
            };
            2
        ],
        host: None,
        invited: Vec::new(),
        slow: false,
        your: Some(0),
        started: true,
        over: false,
        stake: None,
        settling: false,
        winners: Vec::new(),
        turn: Vec::new(),
        left_ms: None,
        view: Some(view),
    }
}

#[test]
fn a_room_counts_its_result_once() {
    let mut save = IglooSave::default();
    let mut chess = shown(1, NightGame::Chess, Value::Null);
    assert!(!room_due(&save, &chess));
    (chess.over, chess.winners) = (true, vec![0]);
    room(&mut save, &chess, false);
    room(&mut save, &chess, false);
    let mut save = restarted(&save);
    assert!(!room_due(&save, &chess));
    (chess.id, chess.winners) = (2, vec![1]);
    room(&mut save, &chess, true);
    (chess.id, chess.winners) = (3, Vec::new());
    room(&mut save, &chess, false);
    // Left: no longer in it.
    (chess.id, chess.your) = (4, None);
    room(&mut save, &chess, false);
    assert_eq!(
        save.stats.games["chess"].friends,
        Results {
            won: 1,
            drawn: 1,
            lost: 0
        }
    );
    assert_eq!(
        save.stats.games["chess"].solo,
        Results {
            won: 0,
            drawn: 0,
            lost: 1
        }
    );
}

#[test]
fn each_roll_of_my_dice_once() {
    let at = |round, mine: &[u8], reveal: bool| {
        let reveal = if reveal {
            json!({ "dice": [], "caller": 0, "found": 0, "loser": 0 })
        } else {
            Value::Null
        };
        shown(
            9,
            NightGame::Dice,
            json!({ "mine": mine, "round": round, "reveal": reveal }),
        )
    };
    let mut save = IglooSave::default();
    for view in [
        at(0, &[1, 1, 6], false),
        at(0, &[1, 1, 6], false),
        at(1, &[1, 6], true),
        at(1, &[2, 3], false),
        at(0, &[1, 1, 6], false),
    ] {
        room(&mut save, &view, true);
        save = restarted(&save);
    }
    assert_eq!(save.stats.dice, [2, 1, 1, 0, 0, 1]);
}

#[test]
fn a_round_for_the_pot_once() {
    let hands = serde_json::to_value(round([9, 7]).hands).unwrap();
    let seat = json!({ "hands": hands, "asks": false, "insured": 0, "picked": false, "score": 0, "last": 0 });
    let at = |round: u32, phase: &str| {
        shown(
            5,
            NightGame::Igloo21,
            json!({ "round": round, "beat": 2, "phase": phase, "walrus": [9, 6], "seats": [seat, seat] }),
        )
    };
    let mut save = IglooSave::default();
    for view in [
        at(1, "picking"),
        at(1, "looking"),
        at(1, "looking"),
        at(2, "picking"),
        at(2, "over"),
    ] {
        room(&mut save, &view, false);
        save = restarted(&save);
    }
    assert_eq!(
        (
            save.stats.twentyone.pot.rounds,
            save.stats.twentyone.pot.put.up_to_u32()
        ),
        (2, 0)
    );
}

#[test]
fn a_solo_holdem_hand_counts_once() {
    let pal = |key: &str| Pal {
        key: key.into(),
        name: key.into(),
        buddy: banada_core::buddy::Buddy::of(key),
        stage: banada_core::buddy::Stage::Grown,
        hat: None,
        skill: 1,
        worn: None,
    };
    let mut save = IglooSave::default();
    save.poker.solo = Some(Solo::start(3, vec![Some(pal("a")), Some(pal("b"))]));
    let mut solo = save.poker.solo.clone().unwrap();
    let mut game = solo.resume().unwrap();
    let mut over = false;
    // Both all in before the flop.
    while !over {
        let hand = game.hand().unwrap();
        if let Some(seat) = hand.turn() {
            let legal = hand.legal(seat);
            let mv = legal.raise.map_or(Move::Call, |r| Move::Raise { to: r.1 });
            assert!(solo.play(&mut game, seat, mv));
        } else {
            over = !poker::street(&mut game);
        }
        save.poker.solo = Some(solo.clone());
        poker::record(&mut save, &game);
        poker::record(&mut save, &game);
        solo = save.poker.solo.clone().unwrap();
    }
    let h = &save.stats.holdem.solo;
    assert_eq!((h.hands, h.all_ins), (1, 1));
    assert!(h.expected > 0 && h.expected < 1000);
    // Heads up, that ends the game unless the pot is split.
    let record = save
        .stats
        .games
        .get("holdem")
        .map_or(Results::default(), |r| r.solo);
    assert_eq!(record.won + record.lost, u64::from(game.over()));
    let mut again = restarted(&save);
    let game = again.poker.solo.as_mut().unwrap().resume().unwrap();
    poker::record(&mut again, &game);
    assert_eq!(again.stats, save.stats);
}

#[test]
fn where_a_friends_hand_stopped() {
    let cards = vec![Card(0), Card(1)];
    let at = |hand, board: usize, up: bool| {
        let spot = |out| Spot {
            out,
            cards: if up && !out {
                cards.clone()
            } else {
                Vec::new()
            },
            ..Spot::default()
        };
        TableView {
            hand,
            step: 0,
            street: Street::Flop,
            button: 0,
            blinds: (10, 20),
            level: 0,
            board: vec![Card(9); board],
            pots: Vec::new(),
            bet: 0,
            turn: (!up).then_some(0),
            seats: vec![spot(false), spot(false), spot(true)],
            end: None,
        }
    };
    let mut watch = Runout::default();
    // Seen closing on the flop, and kept while the rest comes out.
    assert_eq!(
        [
            watch.see(1, &at(1, 3, false)),
            watch.see(1, &at(1, 3, true)),
            watch.see(1, &at(1, 4, true))
        ],
        [None, Some(3), Some(3)]
    );
    // Before the flop needs no having seen it; later on it does.
    assert_eq!(watch.see(1, &at(2, 0, true)), Some(0));
    assert_eq!(watch.see(1, &at(3, 4, true)), None);
}

#[test]
fn a_checked_round_counts_once_and_a_broken_one_is_dropped_last() {
    use banada_core::fair::{Broken, Promise, Proof};
    let seal = banada_core::fair::Secret::new([1; 32]).seal(1);
    let kept = |round, broken| Kept {
        proof: Proof {
            round,
            seal,
            secret: String::new(),
            seats: vec![],
            plays: vec![],
        },
        promise: Promise {
            round,
            seal,
            seat: 0,
            bet: 5,
            salt: 1,
        },
        broken,
        at: 0,
    };
    let mut save = IglooSave::default();
    proven(&mut save, kept(1, Some(Broken::Cards)));
    proven(&mut save, kept(1, Some(Broken::Cards)));
    assert_eq!(
        (
            save.stats.proven.rounds,
            save.stats.proven.broken,
            save.proofs.len()
        ),
        (1, 1, 1),
        "once"
    );
    assert!(save.stats.since > 0);
    for round in 2..=9 {
        proven(&mut save, kept(round, None));
    }
    let rounds: Vec<u64> = save.proofs.iter().map(|k| k.proof.round).collect();
    assert_eq!(
        (save.stats.proven.rounds, save.stats.proven.broken, rounds),
        (9, 1, vec![1, 6, 7, 8, 9])
    );
}

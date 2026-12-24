//! A game room's holds, apart from Hold'em's, and the Walrus's help. What can
//! go wrong on the way is in `economy::holdem::tests`, which runs through the
//! same code; a whole made-up site is in `shell::games::room::random`.

use banada_core::{gamenight_result::NightGame, hands::Word, holdem as cards, pot::Due};

use super::*;
use crate::games::{
    bricks,
    economy::{
        buy_treat, holdem as money, opened, pot_unit, table_bet, table_heard, walrus, Treat,
        WALRUS_TO,
    },
    holdem::{PokerSave, Returned},
    save::Igloo,
};

const NOW: u64 = 1_800_000_000;

fn purse(shells: u32) -> IglooSave {
    IglooSave {
        shells: shells.into(),
        ..IglooSave::default()
    }
}

/// A purse with a 50-shell seat in a game room (ticket 7).
fn seated() -> IglooSave {
    let mut save = purse(200);
    assert!(buy(&mut save, Whose::Room, 7, 3, 50, NOW));
    save
}

fn due(ticket: u64, stake: u32, pay: u32) -> Due {
    Due {
        ticket,
        game: NightGame::Dice,
        room: 3,
        stake,
        pay,
        place: 1,
        of: 3,
        at: NOW,
    }
}

fn sum(stake: u32, pay: u32) -> Sum {
    Sum {
        ticket: 7,
        stake: stake.into(),
        pay: pay.into(),
        ..Sum::default()
    }
}

fn room(save: &mut IglooSave, owed: &[Due], tickets: &[u64], sure: bool) -> Heard {
    settle(save, Whose::Room, 0, owed, tickets, sure, NOW)
}

#[test]
fn a_rooms_hold_is_paid_or_given_back_once() {
    let mut save = seated();
    assert_eq!(
        (save.shells.up_to_u32(), save.total().up_to_u32()),
        (150, 200)
    );
    assert!(
        !buy(&mut save, Whose::Room, 8, 3, 25, NOW) && !money::can_buy(&save, cards::Kind::Chips),
        "one hold over everything"
    );
    assert_eq!(room(&mut save, &[], &[7], true), Heard::default());
    assert_eq!(
        room(&mut save, &[], &[], false),
        Heard::default(),
        "not while a post is on its way"
    );
    let end = [due(7, 50, 150)];
    assert_eq!(
        room(&mut save, &end, &[], true),
        Heard {
            got: vec![7],
            counted: vec![7],
            sums: vec![sum(50, 150)],
            ..Heard::default()
        }
    );
    assert_eq!(
        (
            save.shells.up_to_u32(),
            save.total().up_to_u32(),
            save.poker.hold
        ),
        (300, 300, None)
    );
    assert_eq!(
        room(&mut save, &end, &[], true),
        Heard {
            got: vec![7],
            ..Heard::default()
        }
    );
    assert_eq!(save.shells.up_to_u32(), 300);

    // Gone: back. Still there after all: down again. Then lost.
    let mut save = seated();
    assert_eq!(room(&mut save, &[], &[], true).back.up_to_u32(), 50);
    assert_eq!((save.shells.up_to_u32(), save.poker.hold), (200, None));
    room(&mut save, &[], &[7], true);
    assert_eq!(
        (
            save.shells.up_to_u32(),
            save.poker.hold.map(|h| (h.ticket, h.room))
        ),
        (150, Some((7, true)))
    );
    assert_eq!(room(&mut save, &[due(7, 50, 0)], &[], true).counted, [7]);
    assert_eq!(
        (save.shells.up_to_u32(), save.total().up_to_u32()),
        (150, 150)
    );

    // A sum the rules can't come to: only the buy-in comes back.
    let mut save = seated();
    assert_eq!(
        room(&mut save, &[due(7, 50, 151)], &[], true),
        Heard {
            got: vec![7],
            ..Heard::default()
        }
    );
    assert_eq!((save.shells.up_to_u32(), save.poker.hold), (200, None));
}

#[test]
fn holdems_answers_never_touch_a_rooms_hold_nor_the_other_way_round() {
    let nothing = cards::Answer {
        word: Word::Ok,
        ..cards::Answer::default()
    };
    let theirs = cards::Due {
        ticket: 7,
        game: 1,
        kind: cards::Kind::Shells(50),
        stake: 50,
        pay: 100,
        place: 1,
        of: 2,
        real: 2,
        knockouts: 0,
        marks: vec![],
        at: NOW,
    };
    let owed = cards::Answer {
        owed: vec![theirs],
        ticket: Some(7),
        ..nothing.clone()
    };

    let mut save = seated();
    let before = save.clone();
    for answer in [&nothing, &owed] {
        assert!(money::heard(&mut save, answer, true, NOW).got.is_empty());
        assert_eq!(save, before);
    }
    assert_eq!(
        (
            money::give_up(&mut save, NOW + SILENT_SECS).up_to_u32(),
            &save
        ),
        (0, &before)
    );
    // Given back by the room: Hold'em still leaves the entry alone, and isn't
    // asked about it.
    assert_eq!(
        give_up(&mut save, Whose::Room, NOW + SILENT_SECS).up_to_u32(),
        50
    );
    let before = save.clone();
    assert!(money::heard(&mut save, &owed, true, NOW).got.is_empty());
    assert_eq!(save, before);
    assert!(
        !money::owing(&save, NOW + SILENT_SECS) && owing(&save, Whose::Room, NOW + SILENT_SECS)
    );

    let mut save = purse(200);
    assert!(money::buy(&mut save, 7, 1, cards::Kind::Shells(50), NOW));
    let before = save.clone();
    assert_eq!(room(&mut save, &[], &[], true), Heard::default());
    assert_eq!(
        room(&mut save, &[due(7, 50, 150)], &[7], true),
        Heard::default()
    );
    assert_eq!(
        (
            give_up(&mut save, Whose::Room, NOW + SILENT_SECS).up_to_u32(),
            &save
        ),
        (0, &before)
    );
}

#[test]
fn todays_files_read_the_same_and_a_new_field_never_damages_one() {
    let old: IglooSave = serde_json::from_str(r#"{"shells":9,"poker":{"hold":{"ticket":4,"game":2,"shells":25,"since":8},"returned":[[2,25],[3,50,900]]}}"#).unwrap();
    assert_eq!(old.poker.hold.map(|h| (h.chips, h.room)), Some((25, false)));
    assert!(old.helped == 0 && old.poker.returned.iter().all(|r| !r.room));
    let written = serde_json::to_string(&old.poker).unwrap();
    assert!(
        !written.contains("room") && written.contains("[[2,25,0],[3,50,900]]"),
        "{written}"
    );

    let mut save = seated();
    give_up(&mut save, Whose::Room, NOW + SILENT_SECS);
    assert!(buy(&mut save, Whose::Room, 8, 3, 25, NOW));
    let written = serde_json::to_string(&save.poker).unwrap();
    assert!(
        written.contains(r#""room":true"#) && written.contains("[[7,50,"),
        "{written}"
    );
    let kept: IglooSave = serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert_eq!(kept.poker, save.poker);

    let odd: IglooSave = serde_json::from_str(r#"{"shells":9,"helped":"lots","poker":{"hold":{"ticket":4,"shells":25,"room":{"table":2}},"returned":[[2,25,0,"x"]]}}"#).unwrap();
    assert_eq!(
        (
            odd.shells.up_to_u32(),
            odd.helped,
            odd.poker.hold.map(|h| h.room),
            odd.poker.returned[0].room
        ),
        (9, 0, Some(true), true)
    );
    for helped in ["-1", "1.5", "null", "[]"] {
        let save: IglooSave =
            serde_json::from_str(&format!(r#"{{"shells":9,"helped":{helped}}}"#)).unwrap();
        assert_eq!((save.shells.up_to_u32(), save.helped), (9, 0));
    }
}

/// An igloo where the Walrus has just helped somebody with `shells` left.
fn helped(shells: u32) -> Igloo {
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| {
        opened(s, 1);
        s.shells = shells.into();
    });
    assert!(igloo.update(walrus));
    igloo
}

#[test]
fn yesterdays_help_cannot_pay_todays_buy_in() {
    let mut igloo = helped(0);
    assert_eq!(
        (igloo.get().shells.up_to_u32(), igloo.get().helped),
        (WALRUS_TO, WALRUS_TO)
    );
    assert!(!can_pay(igloo.get(), 25) && can_pay(igloo.get(), 0));
    // A new day, its shells, and the buddy wipe that keeps the purse.
    igloo.update(|s| opened(s, 2));
    let day = igloo.get().shells.up_to_u32() - WALRUS_TO;
    assert!(
        can_pay(igloo.get(), day.min(25)) && !can_pay(igloo.get(), day + 1),
        "only what was earned since"
    );
    igloo.wipe(false);
    assert_eq!(igloo.get().helped, WALRUS_TO);
    igloo.wipe(true);
    assert_eq!(igloo.get().helped, 0);
}

#[test]
fn shells_spent_take_the_help_with_them() {
    let mut igloo = helped(10);
    assert_eq!(
        (igloo.get().total().up_to_u32(), igloo.get().helped),
        (WALRUS_TO, 40)
    );
    // Three sardines are 45: what is left, 5, is all the help there can be.
    for _ in 0..3 {
        assert!(igloo.update(|s| buy_treat(s, Treat::Sardine)));
    }
    assert_eq!(
        (igloo.get().total().up_to_u32(), igloo.get().helped),
        (5, 5)
    );
    igloo.update(|s| s.shells += 45);
    assert!(can_pay(igloo.get(), 25) && !can_pay(igloo.get(), 50));
    // A seat's shells are still the player's: nothing changes by buying one,
    // and the total stays right.
    assert!(igloo.update(|s| buy(s, Whose::Room, 7, 1, 25, NOW)));
    assert_eq!(
        (
            igloo.get().shells.up_to_u32(),
            igloo.get().total().up_to_u32(),
            igloo.get().helped
        ),
        (25, 50, 5)
    );
    igloo.update(|s| room(s, &[due(7, 25, 0)], &[], true));
    assert_eq!(
        (igloo.get().total().up_to_u32(), igloo.get().helped),
        (25, 5)
    );
}

#[test]
fn a_bet_at_igloo_21_does_not_launder_it() {
    use banada_core::table::{Answer, Phase, Settled};
    let over = |round, back| Answer {
        phase: Phase::Betting,
        round,
        owed: vec![Settled {
            round: round - 1,
            staked: 50,
            back,
            bonus: false,
            at: 0,
        }],
        ..Answer::default()
    };
    // The friends' table holds the bet: still the player's, help and all.
    let mut igloo = helped(0);
    assert!(igloo.update(|s| table_bet(s, 7, 50, false)));
    assert_eq!(
        (igloo.get().total().up_to_u32(), igloo.get().helped),
        (50, 50)
    );
    igloo.update(|s| table_heard(s, &over(8, 100), true));
    assert!(
        can_pay(igloo.get(), 50) && !can_pay(igloo.get(), 100),
        "only the winnings can buy in"
    );
    // Lost, the help is spent.
    let mut igloo = helped(0);
    assert!(igloo.update(|s| table_bet(s, 7, 50, false)));
    igloo.update(|s| table_heard(s, &over(8, 0), true));
    assert_eq!(
        (igloo.get().total().up_to_u32(), igloo.get().helped),
        (0, 0)
    );
    // A solo hand takes its bet out of the purse until it ends.
    let mut igloo = helped(0);
    igloo.update(|s| {
        crate::games::blackjack::set_up(
            s,
            crate::games::blackjack::Stake::Shells(50),
            &[5, 6],
            &[&[4, 5]],
        )
    });
    assert_eq!(
        igloo.get().helped,
        50,
        "not forgotten while the cards are out"
    );
    igloo.update(crate::games::blackjack::stand);
    let save = igloo.get();
    assert_eq!(save.helped, save.total().up_to_u32().min(50));
    assert!(!can_pay(save, 25) || save.shells.up_to_u32() >= 75);
}

/// A village that makes shells by the million.
fn rich() -> IglooSave {
    let mut save = IglooSave::default();
    save.bricks.crew = [100; 6];
    save.shells = bricks::minutes_of_work(&save, 100 * 240);
    save
}

#[test]
fn a_buy_in_is_a_piece_of_ones_own_village() {
    let poor = IglooSave::default();
    for (chips, minutes) in [(25, 10), (50, 60), (100, 240)] {
        assert_eq!(pot_unit(&poor, chips), 1u32);
        let save = rich();
        let (bet, work) = (price(&save, chips), bricks::minutes_of_work(&save, minutes));
        assert!(
            bet <= work && bet.times(10) >= work.times(9),
            "{chips}: {bet:?} of {work:?}"
        );
    }
    assert_eq!(pot_unit(&rich(), 0), 1u32);
}

#[test]
fn a_big_seat_is_held_given_back_held_again_and_owed_at_its_own_unit() {
    let start = rich();
    let (unit, bet, had) = (pot_unit(&start, 100), price(&start, 100), start.shells);
    let mut save = start.clone();
    assert!(buy(&mut save, Whose::Room, 7, 3, 100, NOW));
    assert_eq!((save.shells + bet, save.total()), (had, had));
    // The village grows: the seat stays what it was.
    save.bricks.crew = [200; 6];
    assert_eq!(room(&mut save, &[], &[], true).back, bet);
    assert_eq!((save.shells, save.poker.returned[0].unit), (had, unit));
    // Read back from the file, the large unit and all.
    let text = serde_json::to_string(&save.poker).unwrap();
    assert_eq!(
        serde_json::from_str::<PokerSave>(&text).unwrap(),
        save.poker
    );
    room(&mut save, &[], &[7], true);
    assert_eq!(
        (save.shells + bet, save.poker.hold.map(|h| h.unit)),
        (had, Some(unit))
    );
    // Given back again, spent, then lost after all: owed in full.
    room(&mut save, &[], &[], true);
    save.shells = Shells::ZERO;
    assert_eq!(room(&mut save, &[due(7, 100, 0)], &[], true).counted, [7]);
    assert_eq!(save.poker.owes, bet);
    let text = serde_json::to_string(&save.poker).unwrap();
    assert_eq!(serde_json::from_str::<PokerSave>(&text).unwrap().owes, bet);
    let huge = Returned {
        ticket: 1,
        chips: 100,
        unit: Shells::PURSE,
        at: 2,
        ..Returned::default()
    };
    assert_eq!(
        serde_json::from_str::<Returned>(&serde_json::to_string(&huge).unwrap()).unwrap(),
        huge
    );
}

#[test]
fn a_days_winnings_stop_at_the_limit_and_then_it_is_for_the_trophy() {
    let mut save = purse(10_000);
    assert_eq!(limit(&save), Shells::from(400u32));
    // Three friends beaten at 100: 300 won. Losses free no room.
    let win = |save: &mut IglooSave, ticket, pay| {
        assert!(buy(save, Whose::Room, ticket, 3, 100, NOW));
        room(
            save,
            &[Due {
                of: 6,
                ..due(ticket, 100, pay)
            }],
            &[],
            true,
        )
        .sums[0]
    };
    assert!(!win(&mut save, 1, 400).cut);
    win(&mut save, 2, 0);
    assert_eq!(
        (save.shells.up_to_u32(), room_left(&save).up_to_u32()),
        (10_200, 100)
    );
    let cut = win(&mut save, 3, 400);
    assert_eq!(
        (
            cut.stake.up_to_u32(),
            cut.pay.up_to_u32(),
            cut.cut,
            save.shells.up_to_u32()
        ),
        (100, 200, true, 10_300)
    );
    // Nothing is staked, and nothing is won.
    assert!(price(&save, 100).is_zero() && buy(&mut save, Whose::Room, 4, 3, 100, NOW));
    assert_eq!(
        (
            save.shells.up_to_u32(),
            save.poker.hold.map(|h| (h.free, h.chips))
        ),
        (10_300, Some((true, 100)))
    );
    let sum = room(
        &mut save,
        &[Due {
            of: 6,
            ..due(4, 100, 400)
        }],
        &[],
        true,
    )
    .sums[0];
    assert!(sum.free && sum.pay.is_zero() && came_to(&sum).contains("trophy"));
    assert_eq!(save.shells.up_to_u32(), 10_300);
    // A big village's limit is four hours of its work.
    assert_eq!(limit(&rich()), bricks::minutes_of_work(&rich(), 240));
}

#[test]
fn a_seat_saved_before_units_is_a_flat_one() {
    let old: PokerSave = serde_json::from_str(r#"{"hold":{"ticket":7,"game":3,"shells":50,"since":10,"room":true},"returned":[[8,25,9]],"owes":12}"#).unwrap();
    assert_eq!(
        (
            old.hold.map(|h| h.put().up_to_u32()),
            old.returned[0].put().up_to_u32(),
            old.owes.up_to_u32()
        ),
        (Some(50), 25, 12)
    );
    let mut save = rich();
    save.poker = old;
    let had = save.shells;
    room(&mut save, &[due(7, 50, 100)], &[], true);
    // Fifty back, fifty won, less what was owed.
    assert_eq!(save.shells.checked_sub(had), Some(88u32.into()));
}

/// A day's work is not risked for a few minutes' worth of what is left.
#[test]
fn a_seat_with_little_left_to_win_is_for_the_trophy() {
    let mut save = IglooSave::default();
    save.bricks.crew = [100; 6];
    let (unit, free) = super::terms(&save, 100);
    assert!(!free);
    save.today.pot_won = super::limit(&save).saturating_sub(unit.times(10));
    assert!(super::terms(&save, 100).1);
    // A seat already down keeps what it was bought against, Thaw or not.
    save.today.pot_won = Default::default();
    let bought = super::room_for(&save, 100, unit);
    save.bricks.crew = [0; 6];
    assert!(super::room_for(&save, 100, unit) >= unit.times(100) && bought >= unit.times(100));
}

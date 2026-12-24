//! What goes wrong on the way, one by one. All of it at random, with the
//! page's own transport, is in `shell::games::holdem::friends::random`.

use std::fs;

use super::*;
use crate::games::economy::{walrus, walrus_would_help};

const NOW: u64 = 1_800_000_000;
const SHELLS: Kind = Kind::Shells(50);

fn purse(shells: u32) -> IglooSave {
    IglooSave {
        shells: shells.into(),
        ..IglooSave::default()
    }
}

/// A purse with a seat at a 50-shell game bought (ticket 7).
fn seated() -> IglooSave {
    let mut save = purse(200);
    assert!(buy(&mut save, 7, 1, SHELLS, NOW));
    save
}

/// The tickets to say `got` for.
fn heard(save: &mut IglooSave, answer: &Answer, sure: bool, now: u64) -> Vec<u64> {
    super::heard(save, answer, sure, now).got
}

fn answer() -> Answer {
    Answer {
        word: Word::Ok,
        game: 1,
        ..Answer::default()
    }
}

fn due(ticket: u64, kind: Kind, pay: u32) -> Due {
    Due {
        ticket,
        game: 1,
        kind,
        stake: stake(kind),
        pay,
        place: 1,
        of: 2,
        real: 2,
        knockouts: 0,
        marks: vec![],
        at: NOW,
    }
}

fn owed(due: Due) -> Answer {
    Answer {
        owed: vec![due],
        ..answer()
    }
}

fn with_ticket(ticket: u64) -> Answer {
    Answer {
        ticket: Some(ticket),
        ..answer()
    }
}

fn back(ticket: u64, shells: u32) -> Returned {
    Returned {
        ticket,
        chips: shells,
        at: NOW,
        ..Returned::default()
    }
}

/// What the purse holds and what is the player's.
fn money(save: &IglooSave) -> (u32, u32) {
    (save.shells.up_to_u32(), save.total().up_to_u32())
}

/// The same answer again changes nothing.
fn again(save: &mut IglooSave, answer: &Answer) {
    let before = save.clone();
    heard(save, answer, true, NOW);
    assert_eq!(*save, before);
}

#[test]
fn a_seat_leaves_the_purse_but_stays_the_players() {
    let mut save = seated();
    assert_eq!(money(&save), (150, 200));
    assert!(!buy(&mut save, 8, 1, SHELLS, NOW), "one at a time");
    assert_eq!(save.shown(), 150);
    undo(&mut save, 8);
    assert_eq!(money(&save), (150, 200), "not that one");
    undo(&mut save, 7);
    assert_eq!((money(&save), save.poker.hold), ((200, 200), None));
    assert!(
        !buy(&mut purse(24), 1, 1, Kind::Shells(25), NOW),
        "can't afford it"
    );
    assert!(
        !buy(&mut purse(500), 1, 1, Kind::Shells(30), NOW),
        "no such buy-in"
    );
    assert!(!buy(&mut purse(500), 0, 1, SHELLS, NOW), "no ticket");
    // A chips game costs nothing and still has its ticket.
    let mut save = purse(0);
    assert!(buy(&mut save, 3, 1, Kind::Chips, NOW));
    assert_eq!(
        (money(&save), save.poker.hold.map(|h| h.chips)),
        ((0, 0), Some(0))
    );
}

#[test]
fn a_restart_or_a_game_that_never_starts_gives_it_back() {
    // The site started over, the lobby was left, or a late seat was refused:
    // the ticket is gone either way.
    for gone in [
        answer(),
        with_ticket(99),
        Answer {
            game: 5,
            phase: Phase::Acting,
            ..answer()
        },
    ] {
        let mut save = seated();
        assert!(heard(&mut save, &gone, true, NOW).is_empty());
        assert_eq!(
            (money(&save), save.poker.hold, &save.poker.returned),
            ((200, 200), None, &vec![back(7, 50)])
        );
        again(&mut save, &gone);
    }
    // Not while the post may still be on its way, nor from an answer this
    // app can't read.
    for (quiet, sure) in [
        (answer(), false),
        (
            Answer {
                phase: Phase::Unknown,
                ..answer()
            },
            true,
        ),
    ] {
        let mut save = seated();
        heard(&mut save, &quiet, sure, NOW);
        assert_eq!(money(&save), (150, 200));
    }
}

#[test]
fn leaving_mid_game_keeps_the_hold_until_the_end() {
    let mut save = seated();
    let playing = Answer {
        phase: Phase::Acting,
        ..with_ticket(7)
    };
    heard(&mut save, &playing, true, NOW);
    again(&mut save, &playing);
    assert_eq!(money(&save), (150, 200));
    // Its seat played by itself and came second of four.
    let end = owed(Due {
        place: 2,
        of: 4,
        real: 4,
        ..due(7, SHELLS, 70)
    });
    assert_eq!(heard(&mut save, &end, true, NOW), [7]);
    assert_eq!(
        (money(&save), save.poker.hold, &save.poker.done),
        ((220, 220), None, &vec![7])
    );
    again(&mut save, &end);
}

#[test]
fn a_due_waits_for_a_pc_that_was_off() {
    let mut save = seated();
    let end = owed(due(7, SHELLS, 100));
    // Weeks later, and not even a sure answer.
    assert_eq!(heard(&mut save, &end, false, NOW + 40 * 86_400), [7]);
    assert_eq!(money(&save), (250, 250));
    again(&mut save, &end);
}

#[test]
fn a_lost_post_comes_back_and_a_late_one_is_still_counted() {
    for (pay, after) in [(0, 150), (100, 250)] {
        let mut save = seated();
        heard(&mut save, &answer(), true, NOW);
        assert_eq!(money(&save), (200, 200));
        // It arrived after all: the shells go down again, and the game is played.
        let playing = with_ticket(7);
        heard(&mut save, &playing, true, NOW);
        assert_eq!(
            (
                money(&save),
                save.poker.hold.map(|h| (h.ticket, h.chips)),
                save.poker.returned.len()
            ),
            ((150, 200), Some((7, 50)), 0)
        );
        again(&mut save, &playing);
        let end = owed(due(7, SHELLS, pay));
        assert_eq!(heard(&mut save, &end, true, NOW), [7]);
        assert_eq!(
            (money(&save), &save.poker.returned, &save.poker.done),
            ((after, after), &vec![], &vec![7])
        );
        again(&mut save, &end);
    }
    // Spent meanwhile: they stay given back until the game is counted.
    let mut save = seated();
    heard(&mut save, &answer(), true, NOW);
    save.shells = 10u32.into();
    again(&mut save, &with_ticket(7));
    // The shells were spent meanwhile: never below nothing.
    let mut save = seated();
    heard(&mut save, &answer(), true, NOW);
    save.shells = 10u32.into();
    heard(&mut save, &owed(due(7, SHELLS, 0)), true, NOW);
    assert_eq!((money(&save), save.poker.owes.up_to_u32()), ((0, 0), 40));
    // What is still to pay comes out of the next shells earned, not of the
    // Walrus's help.
    assert!(crate::games::economy::walrus(&mut save));
    assert_eq!(
        (save.shells, save.poker.owes.up_to_u32()),
        (WALRUS_TO.into(), 40)
    );
    assert_eq!(
        (
            crate::games::economy::earn(&mut save, 30u32),
            save.shells,
            save.poker.owes.up_to_u32()
        ),
        (30u32.into(), WALRUS_TO.into(), 10)
    );
    assert_eq!(
        (
            crate::games::economy::earn(&mut save, 60u32),
            save.shells,
            save.poker.owes.up_to_u32()
        ),
        (60u32.into(), (WALRUS_TO + 50).into(), 0)
    );
}

#[test]
fn of_two_pcs_the_one_the_site_took_is_paid() {
    let (mut first, mut second) = (seated(), purse(200));
    assert!(buy(&mut second, 8, 1, SHELLS, NOW));
    let playing = with_ticket(7);
    heard(&mut first, &playing, true, NOW);
    heard(&mut second, &playing, true, NOW);
    assert_eq!((money(&first), money(&second)), ((150, 200), (200, 200)));
    let end = owed(due(7, SHELLS, 100));
    assert_eq!(heard(&mut first, &end, true, NOW), [7]);
    assert!(
        heard(&mut second, &end, true, NOW).is_empty(),
        "another PC's"
    );
    assert_eq!((money(&first), money(&second)), ((250, 250), (200, 200)));
}

#[test]
fn a_crash_before_got_pays_once() {
    let mut save = seated();
    let end = owed(due(7, SHELLS, 100));
    heard(&mut save, &end, true, NOW);
    let mut kept: IglooSave = serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert_eq!(heard(&mut kept, &end, true, NOW), [7], "said again");
    assert_eq!(money(&kept), (250, 250));
}

#[test]
fn an_impossible_sum_is_not_paid() {
    let wrong = [
        due(7, SHELLS, 301),
        Due {
            stake: 25,
            ..due(7, SHELLS, 100)
        },
        due(7, Kind::Shells(100), 100),
        due(7, Kind::Chips, 40),
        Due {
            kind: Kind::Shells(30),
            ..due(7, SHELLS, 60)
        },
    ];
    for bad in wrong {
        let mut save = seated();
        assert_eq!(
            heard(&mut save, &owed(bad.clone()), true, NOW),
            [7],
            "{bad:?}"
        );
        assert_eq!(
            (money(&save), save.poker.finished),
            ((200, 200), false),
            "{bad:?}"
        );
        again(&mut save, &owed(bad));
    }
    let mut save = purse(10);
    buy(&mut save, 3, 1, Kind::Chips, NOW);
    heard(&mut save, &owed(due(3, Kind::Chips, 66)), true, NOW);
    assert_eq!(money(&save), (10, 10));
}

#[test]
fn a_full_disk_on_the_site_keeps_the_hold() {
    let mut save = seated();
    let settling = Answer {
        phase: Phase::Shown,
        settling: true,
        ..with_ticket(7)
    };
    heard(&mut save, &settling, true, NOW);
    again(&mut save, &settling);
    assert_eq!(money(&save), (150, 200));
}

#[test]
fn a_day_of_silence_gives_it_back_and_the_game_is_still_counted() {
    let mut save = seated();
    assert_eq!(give_up(&mut save, NOW + SILENT_SECS - 1).up_to_u32(), 0);
    // Being heard from moves the day on.
    heard(&mut save, &with_ticket(7), true, NOW + 7200);
    assert_eq!(give_up(&mut save, NOW + SILENT_SECS).up_to_u32(), 0);
    assert_eq!(give_up(&mut save, NOW + 7200 + SILENT_SECS).up_to_u32(), 50);
    assert_eq!(
        (
            money(&save),
            give_up(&mut save, NOW + 10 * SILENT_SECS).up_to_u32()
        ),
        ((200, 200), 0)
    );
    assert_eq!(heard(&mut save, &owed(due(7, SHELLS, 100)), true, NOW), [7]);
    assert_eq!(money(&save), (250, 250));
    again(&mut save, &owed(due(7, SHELLS, 100)));
}

#[test]
fn signed_in_as_somebody_else_it_comes_back_and_is_put_right_later() {
    let mut save = seated();
    // The other account's table knows nothing of the ticket.
    heard(&mut save, &answer(), true, NOW);
    assert_eq!(money(&save), (200, 200));
    heard(&mut save, &owed(due(7, SHELLS, 0)), true, NOW);
    assert_eq!(money(&save), (150, 150));
    again(&mut save, &owed(due(7, SHELLS, 0)));
}

#[test]
fn the_buddy_wipe_keeps_what_is_owed_and_a_clean_one_only_what_was_paid() {
    let dir = std::env::temp_dir().join(format!("banada-holdem-wipe-{}", std::process::id()));
    for everything in [false, true] {
        let mut igloo = crate::games::save::Igloo::open(Some(dir.clone()), "me");
        igloo.update(|s| {
            *s = seated();
            s.poker.done = vec![1];
            s.poker.returned = vec![back(2, 25)];
            s.poker.shark = true;
        });
        igloo.wipe(everything);
        let save = igloo.get();
        let poker = &save.poker;
        assert_eq!((&poker.done, poker.shark), (&vec![1], false));
        if everything {
            assert_eq!(
                (poker.hold, poker.returned.len(), save.total()),
                (None, 0, 0u32.into())
            );
        } else {
            assert_eq!(
                (poker.hold.map(|h| h.ticket), &poker.returned, money(save)),
                (Some(7), &vec![back(2, 25)], (150, 200))
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_walrus_is_no_way_to_buy_in() {
    let mut save = purse(10);
    assert!(walrus(&mut save));
    assert_eq!(save.shells, WALRUS_TO);
    assert!(!can_buy(&save, Kind::Shells(25)) && can_buy(&save, Kind::Chips));
    save.shells = (WALRUS_TO + 25).into();
    assert!(can_buy(&save, Kind::Shells(25)) && !can_buy(&save, SHELLS));
    // And while shells are held he keeps his.
    let mut save = purse(50);
    assert!(buy(&mut save, 7, 1, SHELLS, NOW));
    assert!(!walrus_would_help(&save));
    let mut save = purse(0);
    assert!(buy(&mut save, 7, 1, Kind::Chips, NOW));
    assert!(walrus_would_help(&save));
}

#[test]
fn a_returned_entry_is_read_with_or_without_its_time() {
    let mut save: IglooSave =
        serde_json::from_str(r#"{"poker":{"returned":[[2,25],[3,50,900]]}}"#).unwrap();
    assert_eq!(
        save.poker.returned,
        [
            Returned {
                ticket: 2,
                chips: 25,
                at: 0,
                ..Returned::default()
            },
            Returned {
                ticket: 3,
                chips: 50,
                at: 900,
                ..Returned::default()
            }
        ]
    );
    assert!(!owing(&save, 900 + OWING_SECS));
    date_returned(&mut save, NOW);
    assert_eq!(
        (save.poker.returned[0].at, save.poker.returned[1].at),
        (NOW, 900)
    );
    assert!(owing(&save, NOW + OWING_SECS - 1) && !owing(&save, NOW + OWING_SECS));
    let kept: IglooSave = serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert_eq!(kept.poker.returned, save.poker.returned);
}

#[test]
fn feats_come_with_what_a_game_owes() {
    let mut save = seated();
    heard(
        &mut save,
        &owed(Due {
            real: 3,
            marks: vec![Mark::StoneFace, Mark::NorthernLights],
            ..due(7, SHELLS, 150)
        }),
        true,
        NOW,
    );
    assert!(
        save.poker.finished && save.poker.shark && save.poker.stone_face && save.poker.northern
    );
    let mut save = seated();
    heard(&mut save, &owed(due(7, SHELLS, 100)), true, NOW);
    assert!(save.poker.finished && !save.poker.shark);
}

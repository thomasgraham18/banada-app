use super::*;

const RICH: u32 = 100_000;

fn mains(b: &Bets) -> [u32; 3] {
    b.on.map(|p| p.main)
}

fn pressed(b: &mut Bets, presses: &[Press]) {
    for &p in presses {
        assert_eq!(b.press(p, RICH), None, "{p:?}");
    }
}

#[test]
fn a_click_picks_a_chip_and_a_click_on_the_picked_one_puts_it_on_the_middle() {
    let mut b = Bets::default();
    // No bet yet: another chip is still only picked.
    pressed(&mut b, &[Press::Chip(2)]);
    assert_eq!((mains(&b), b.picked), ([0, 0, 0], 2));
    // Clicked again it goes on.
    pressed(&mut b, &[Press::Chip(2)]);
    assert_eq!((mains(&b), b.picked), ([0, 25, 0], 2));
    pressed(&mut b, &[Press::Chip(0)]);
    assert_eq!((mains(&b), b.picked), ([0, 25, 0], 0));
    // Clicked again it goes on; a ring takes the picked one.
    pressed(&mut b, &[Press::Chip(0), Press::Ring(MIDDLE), Press::Ring(2)]);
    assert_eq!(mains(&b), [0, 35, 5]);
}

#[test]
fn the_first_hand_is_the_middle_one() {
    let mut b = Bets::default();
    assert_eq!(b.press(Press::Ring(0), RICH), Some(Full::Ring(MIDDLE)));
    assert_eq!(b.press(Press::Tab(MIDDLE, 0), RICH), Some(Full::Ring(MIDDLE)));
    assert_eq!((b.total(), b.can_undo()), (0, false));
}

#[test]
fn the_table_shares_the_top_bet_and_a_chip_too_large_puts_down_what_fits() {
    let mut b = Bets::default();
    // 100 in the middle and 75 on the right: 25 are left for a chip of 100.
    pressed(&mut b, &[Press::Chip(4), Press::Chip(4), Press::Chip(2), Press::Ring(2), Press::Ring(2), Press::Ring(2), Press::Chip(4), Press::Ring(0)]);
    assert_eq!((mains(&b), b.mains()), ([25, 100, 75], MAX_BET));
}

#[test]
fn limits_of_the_table_the_purse_and_a_side_bet() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(4), Press::Chip(4), Press::Ring(2)]);
    // 200 on the whole table: nothing more goes on any place.
    assert_eq!((b.mains(), b.press(Press::Ring(0), RICH), b.press(Press::Ring(MIDDLE), RICH)), (200, Some(Full::Pile(0)), Some(Full::Pile(MIDDLE))));
    assert!(!b.can_double(RICH) && !b.can_max(RICH));
    // A side bet takes what fits of the chip, up to 25, and they are no part
    // of the table's 200.
    // The 100 is not for a side bet.
    assert_eq!(b.press(Press::Tab(MIDDLE, 1), RICH), Some(Full::Side(MIDDLE, 1)));
    pressed(&mut b, &[Press::Chip(2), Press::Tab(MIDDLE, 1), Press::Tab(2, 0)]);
    assert_eq!((b.on[MIDDLE].sides, b.on[2].sides), ([0, 25, 0], [25, 0, 0]));
    assert_eq!(b.press(Press::Tab(2, 0), RICH), Some(Full::Side(2, 0)));
    // The purse: what fits of it.
    let mut b = Bets::default();
    b.press(Press::Chip(4), 37);
    b.press(Press::Chip(4), 37);
    assert_eq!(mains(&b), [0, 37, 0]);
    assert_eq!(b.press(Press::Ring(2), 37), Some(Full::Pile(2)));
    // A side bet under 5 is not taken.
    let mut b = Bets::default();
    b.press(Press::Chip(2), 28);
    b.press(Press::Chip(2), 28);
    assert_eq!(b.press(Press::Tab(MIDDLE, 0), 28), Some(Full::Side(MIDDLE, 0)));
    assert_eq!(b.total(), 25);
}

#[test]
fn a_bet_under_five_cant_be_dealt() {
    let mut b = Bets::default();
    b.press(Press::Chip(2), 3);
    b.press(Press::Chip(2), 3);
    assert_eq!(mains(&b), [0, 3, 0]);
    assert_eq!(b.places(), Err(()));
    let mut b = Bets::default();
    b.press(Press::Chip(2), 28);
    b.press(Press::Chip(2), 28);
    b.press(Press::Ring(2), 28);
    assert_eq!((mains(&b), b.places()), ([0, 25, 3], Err(())));
}

#[test]
fn places_are_dealt_from_the_walrus_left() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(0), Press::Ring(0), Press::Ring(2)]);
    let spots: Vec<usize> = b.places().unwrap().iter().map(|p| p.0).collect();
    assert_eq!(spots, [2, 1, 0]);
}

#[test]
fn double_and_max_go_where_the_last_chip_went_and_undo_takes_one_click_back() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Chip(2), Press::Chip(0), Press::Ring(0), Press::Double]);
    assert_eq!(mains(&b), [10, 25, 0]);
    pressed(&mut b, &[Press::Max]);
    assert_eq!(mains(&b), [175, 25, 0]);
    pressed(&mut b, &[Press::Undo]);
    assert_eq!(mains(&b), [10, 25, 0]);
    pressed(&mut b, &[Press::Clear]);
    assert_eq!(b.total(), 0);
    pressed(&mut b, &[Press::Undo, Press::Undo, Press::Undo]);
    assert_eq!(mains(&b), [0, 25, 0]);
    pressed(&mut b, &[Press::Undo]);
    assert_eq!((b.total(), b.can_undo(), b.can_clear()), (0, false, false));
    // Doubling needs the whole of it.
    let mut b = Bets::default();
    b.press(Press::Chip(2), 40);
    b.press(Press::Chip(2), 40);
    assert!(!b.can_double(40) && b.can_max(40) && b.most(40) == 40);
}

#[test]
fn a_treat_takes_the_bets_place_and_a_chip_starts_anew() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Chip(2), Press::Ring(2), Press::Treat(Treat::Sardine)]);
    assert!(b.treat.is_some() && !b.outer() && b.can_undo());
    // Off again: the chips are where they were.
    pressed(&mut b, &[Press::Treat(Treat::Sardine)]);
    assert_eq!(mains(&b), [0, 25, 25]);
    // Picking another chip takes the treat off; a click on it puts it down.
    pressed(&mut b, &[Press::Treat(Treat::Salmon), Press::Chip(0)]);
    assert_eq!((mains(&b), b.treat), ([0, 0, 0], None));
    pressed(&mut b, &[Press::Chip(0)]);
    assert_eq!(mains(&b), [0, 5, 0]);
}

#[test]
fn the_bet_is_remembered_in_shells_and_put_back_without_the_side_bets() {
    let unit = |n: u32| Shells::from(n);
    let mut b = Bets::default();
    b.at(unit(90_000), RICH);
    pressed(&mut b, &[Press::Chip(2), Press::Chip(2), Press::Ring(2), Press::Tab(MIDDLE, 2)]);
    b.put_back(unit(90_000), RICH);
    assert_eq!((mains(&b), b.side_total(), b.can_undo()), ([0, 25, 25], 0, false));
    assert!(b.same_as(&[(1, 25), (2, 25)], unit(90_000)));
    // A chip grows: 2.25M is 15 chips of 130,000 nearest, in fives.
    b.at(unit(130_000), RICH);
    assert_eq!(mains(&b), [0, 15, 15]);
    assert!(!b.same_as(&[(1, 25), (2, 25)], unit(90_000)));
    // Growing again is measured from what was chosen, not from the last.
    b.at(unit(90_000), RICH);
    assert_eq!(mains(&b), [0, 25, 25]);
    // More than there is: the outer place goes first.
    b.at(unit(90_000), 30);
    assert_eq!(mains(&b), [0, 25, 5]);
    b.keep_within(26);
    assert_eq!(mains(&b), [0, 25, 0]);
}

#[test]
fn a_bet_from_the_save_is_worked_out_at_todays_chip() {
    let mut b = Bets::default();
    b.remember(&[(1, 25)], Shells::from(90_000u32));
    b.at(Shells::from(130_000u32), RICH);
    assert_eq!(mains(&b), [0, 15, 0]);
    // What was chosen since is not overwritten by the save.
    b.press(Press::Chip(1), RICH);
    b.remember(&[(1, 200)], Shells::from(90_000u32));
    assert_eq!(mains(&b), [0, 15, 0]);
}

#[test]
fn a_right_click_takes_the_top_chip_and_a_bet_dragged_off_goes_whole() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Chip(2), Press::Ring(2), Press::Tab(2, 0), Press::Chip(0), Press::Ring(2)]);
    assert!(b.peel(2, None, 5));
    assert_eq!((b.on[2].main, b.on[2].sides), (25, [25, 0, 0]));
    // The middle hand stays while another has a bet.
    assert!(!b.peel(MIDDLE, None, 25) && !b.take_off(MIDDLE, None));
    assert_eq!(mains(&b), [0, 25, 25]);
    // The last chip of a hand takes its side bets with it.
    assert!(b.peel(2, None, 25));
    assert_eq!((b.on[2].total(), mains(&b)), (0, [0, 25, 0]));
    assert!(b.take_off(MIDDLE, None));
    assert_eq!(b.total(), 0);
    pressed(&mut b, &[Press::Undo]);
    assert_eq!(mains(&b), [0, 25, 0]);
}

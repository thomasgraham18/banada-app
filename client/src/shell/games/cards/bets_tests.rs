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
fn a_click_on_a_chip_picks_it_and_a_click_on_a_ring_puts_it_down() {
    let mut b = Bets::default();
    // Nothing in hand: a ring takes nothing.
    assert_eq!(b.press(Press::Ring(MIDDLE), RICH), Some(Full::Ring(MIDDLE)));
    assert_eq!(b.why(Press::Ring(MIDDLE), RICH), Why::NoChip);
    // Clicked twice it is still only picked.
    pressed(&mut b, &[Press::Chip(2), Press::Chip(2)]);
    assert_eq!((mains(&b), b.picked, b.up), ([0, 0, 0], 2, true));
    pressed(&mut b, &[Press::Ring(MIDDLE), Press::Chip(0), Press::Ring(MIDDLE), Press::Ring(2)]);
    assert_eq!(mains(&b), [0, 30, 5]);
}

#[test]
fn any_hand_may_be_bet_first_and_every_mix_of_hands_holds() {
    for filled in 1..8u32 {
        let spots: Vec<usize> = (0..3).filter(|i| filled & 1 << i != 0).collect();
        let mut b = Bets::default();
        pressed(&mut b, &[Press::Chip(2)]);
        for &spot in spots.iter().rev() {
            pressed(&mut b, &[Press::Ring(spot), Press::Tab(spot, 0)]);
        }
        let n = spots.len() as u32;
        assert_eq!((b.mains(), b.total()), (25 * n, 50 * n), "{spots:?}");
        let dealt: Vec<usize> = b.places().unwrap().iter().map(|p| p.0).collect();
        assert_eq!(dealt, [2, MIDDLE, 0].into_iter().filter(|i| spots.contains(i)).collect::<Vec<_>>());
        // Max goes on a hand that has a bet, and never past the purse.
        for _ in 0..8 {
            b.press(Press::Max, 500);
            assert!(b.total() <= 500, "{spots:?}");
        }
        // Repeat brings back exactly what lay there.
        let last = b.places().unwrap();
        let mut next = Bets::default();
        next.at(1u32.into(), 100_000);
        let again = next.again(&last, 1u32.into()).unwrap();
        assert_eq!(again, b.on, "{spots:?}");
        // A purse that shrank takes back only what is over.
        b.keep_within(30);
        assert!(b.total() <= 30, "{spots:?}");
        assert!(b.on.iter().all(|p| p.main > 0 || p.sides == [0; 3]), "{spots:?}");
    }
    // A side bet on a bare outer hand brings its chip too.
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Tab(0, 1)]);
    assert_eq!((b.on[0].main, b.on[0].sides, b.on[MIDDLE].total()), (5, [0, 25, 0], 0));
}

#[test]
fn a_chip_too_large_for_the_hand_puts_down_what_fits() {
    let mut b = Bets::default();
    // 175 on the right: 25 are left for a chip of 100.
    pressed(&mut b, &[Press::Chip(4), Press::Ring(MIDDLE), Press::Ring(2), Press::Chip(3), Press::Ring(2), Press::Chip(2), Press::Ring(2), Press::Chip(4), Press::Ring(2)]);
    assert_eq!((mains(&b), b.mains()), ([0, 100, 200], 300));
}

#[test]
fn limits_of_the_table_the_purse_and_a_side_bet() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(4), Press::Ring(MIDDLE), Press::Ring(MIDDLE)]);
    // A hand at its 200 takes no more; another hand still does.
    assert_eq!(b.press(Press::Ring(MIDDLE), RICH), Some(Full::Pile(MIDDLE)));
    // Max goes on to the side bets.
    assert!(!b.can_double(RICH) && b.can_max(RICH));
    pressed(&mut b, &[Press::Ring(2)]);
    assert_eq!(mains(&b), [0, 200, 100]);
    // A side bet takes what fits of the chip, up to 25, over its hand's 200.
    pressed(&mut b, &[Press::Tab(MIDDLE, 1), Press::Chip(2), Press::Tab(2, 0)]);
    assert_eq!((b.on[MIDDLE].sides, b.on[2].sides), ([0, 25, 0], [25, 0, 0]));
    assert_eq!(b.press(Press::Tab(2, 0), RICH), Some(Full::Side(2, 0)));
    // A chip larger than what is left of the purse is refused.
    let mut b = Bets::default();
    b.press(Press::Chip(4), 37);
    assert_eq!(b.press(Press::Ring(MIDDLE), 37), Some(Full::Pile(MIDDLE)));
    pressed(&mut b, &[Press::Chip(2)]);
    assert_eq!(b.press(Press::Ring(MIDDLE), 37), None);
    assert_eq!(b.press(Press::Ring(2), 37), Some(Full::Pile(2)));
    assert_eq!(mains(&b), [0, 25, 0]);
    // A side bet under 5 is not taken.
    let mut b = Bets::default();
    b.press(Press::Chip(2), 28);
    b.press(Press::Ring(MIDDLE), 28);
    assert_eq!(b.press(Press::Tab(MIDDLE, 0), 28), Some(Full::Side(MIDDLE, 0)));
    assert_eq!(b.total(), 25);
}

#[test]
fn a_bet_under_five_cant_be_dealt() {
    let mut b = Bets::default();
    b.on[MIDDLE].main = 3;
    assert_eq!(b.places(), Err(()));
    b.on[MIDDLE].main = 25;
    b.on[2].main = 3;
    assert_eq!(b.places(), Err(()));
}

#[test]
fn max_fills_the_hand_then_its_side_bets_then_the_others() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Ring(MIDDLE), Press::Ring(2), Press::Max]);
    // The last chip went on the right.
    assert_eq!((mains(&b), b.on[2].sides), ([0, 25, 200], [0; 3]));
    pressed(&mut b, &[Press::Max]);
    assert_eq!((b.on[2].sides, b.on[MIDDLE].sides), ([25; 3], [0; 3]));
    pressed(&mut b, &[Press::Max]);
    assert_eq!(mains(&b), [200, 200, 200]);
    pressed(&mut b, &[Press::Max]);
    assert_eq!((b.on[0].sides, b.on[MIDDLE].sides), ([25; 3], [25; 3]));
    assert!(!b.can_max(RICH));
}

#[test]
fn places_are_dealt_from_the_walrus_left() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(0), Press::Ring(MIDDLE), Press::Ring(0), Press::Ring(2)]);
    let spots: Vec<usize> = b.places().unwrap().iter().map(|p| p.0).collect();
    assert_eq!(spots, [2, 1, 0]);
}

#[test]
fn double_and_max_go_where_the_last_chip_went_and_undo_takes_one_click_back() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Ring(MIDDLE), Press::Chip(0), Press::Ring(0), Press::Double]);
    assert_eq!(mains(&b), [10, 25, 0]);
    pressed(&mut b, &[Press::Max]);
    assert_eq!(mains(&b), [200, 25, 0]);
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
    b.press(Press::Ring(MIDDLE), 40);
    assert!(!b.can_double(40) && b.can_max(40) && b.most(40) == 40);
}

#[test]
fn a_new_hand_is_empty_and_repeat_puts_back_every_hand_and_side_bet() {
    let unit = |n: u32| Shells::from(n);
    let mut b = Bets::default();
    b.at(unit(90_000), RICH);
    let last = [(MIDDLE, PlaceBet { main: 25, sides: [0, 0, 10] }), (2, PlaceBet { main: 25, sides: [0; 3] })];
    b.clear_for_next(unit(90_000));
    assert_eq!((b.total(), b.can_undo()), (0, false));
    let again = b.again(&last, unit(90_000)).unwrap();
    // All of it or nothing.
    b.press(Press::Repeat(again), 59);
    assert_eq!(b.total(), 0);
    b.press(Press::Repeat(again), 60);
    assert_eq!((mains(&b), b.on[MIDDLE].sides), ([0, 25, 25], [0, 0, 10]));
    // A chip grows: 2.25M is 15 chips of 130,000 nearest, in fives.
    b.clear_for_next(unit(130_000));
    assert_eq!(b.again(&last, unit(90_000)).unwrap()[MIDDLE].main, 15);
}

#[test]
fn each_hand_has_its_own_top_bet_and_a_full_one_says_so() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(4), Press::Ring(MIDDLE), Press::Ring(MIDDLE), Press::Ring(2), Press::Ring(2), Press::Ring(0)]);
    assert_eq!(mains(&b), [100, 200, 200]);
    assert_eq!(b.press(Press::Ring(MIDDLE), RICH), Some(Full::Pile(MIDDLE)));
    assert_eq!(b.why(Press::Ring(MIDDLE), RICH), Why::Table);
    assert_eq!(b.why(Press::Ring(0), 500), Why::Shells);
}

#[test]
fn a_right_click_takes_the_top_chip_and_a_bet_dragged_off_goes_whole() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Ring(MIDDLE), Press::Ring(2), Press::Tab(2, 0), Press::Chip(0), Press::Ring(2)]);
    b.peel(2, None, 5);
    assert_eq!((b.on[2].main, b.on[2].sides), (25, [25, 0, 0]));
    // The middle hand comes off like any other, and Undo puts it back.
    b.take_off(MIDDLE, None);
    assert_eq!(mains(&b), [0, 0, 25]);
    pressed(&mut b, &[Press::Undo]);
    assert_eq!(mains(&b), [0, 25, 25]);
    // The last chip of a hand takes its side bets with it.
    b.peel(2, None, 25);
    assert_eq!((b.on[2].total(), mains(&b)), (0, [0, 25, 0]));
    b.take_off(MIDDLE, None);
    assert_eq!(b.total(), 0);
    pressed(&mut b, &[Press::Undo]);
    assert_eq!(mains(&b), [0, 25, 0]);
}

#[test]
fn a_side_bet_brings_the_smallest_chip_to_its_hand() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Tab(MIDDLE, 0)]);
    assert_eq!((b.on[MIDDLE].main, b.on[MIDDLE].sides), (5, [25, 0, 0]));
    pressed(&mut b, &[Press::Undo]);
    assert_eq!(b.total(), 0);
    // Not with too little for both.
    assert_eq!(b.press(Press::Tab(MIDDLE, 0), 29), Some(Full::Side(MIDDLE, 0)));
    assert_eq!(b.total(), 0);
}

#[test]
fn the_arrows_walk_the_hands_and_open_one_past_the_last() {
    let mut bets = Bets::default();
    // No hand yet: all three are there to walk.
    bets.step(true);
    assert_eq!(bets.cursor, 2);
    bets.step(false);
    bets.step(false);
    assert_eq!(bets.cursor, 0);
    bets.step(true);
    assert_eq!(bets.cursor, MIDDLE);
    bets.press(Press::Chip(0), 1000);
    bets.press(Press::Ring(MIDDLE), 1000);
    // Left reaches the empty left place too (#57), and Right comes back.
    bets.step(false);
    assert_eq!(bets.cursor, 0);
    bets.step(true);
    assert_eq!(bets.cursor, MIDDLE);
    bets.step(true);
    assert_eq!(bets.cursor, 2);
    bets.press(Press::Ring(bets.cursor), 1000);
    bets.step(true);
    assert_eq!(bets.cursor, 0, "the right is taken: the free one");
    bets.step(false);
    bets.step(false);
    assert_eq!(bets.cursor, MIDDLE);
    // A side bet by its key: that chip, and the picked one stays.
    assert_eq!(bets.press(Press::Quick(MIDDLE, 0, 2), 1000), None);
    assert_eq!((bets.on[MIDDLE].sides[0], bets.picked), (CHIPS[2], 0));
}

#[test]
fn what_is_about_to_be_bet_is_said_in_full() {
    let money = |unit: u32| crate::shell::games::cards::Money { unit: unit.into(), play: false };
    assert_eq!(money(1_500_000).whole(185), "277.5M");
    assert_eq!(money(1_500_000).whole(30), "45M");
    assert_eq!(money(1_000_000).whole(1_275), "1.275B");
    assert_eq!(money(1).whole(125), "125");
}

#[test]
fn the_number_keys_are_back_on_the_middle_hand_next_round() {
    let mut b = Bets::default();
    pressed(&mut b, &[Press::Chip(2), Press::Ring(MIDDLE), Press::Ring(2)]);
    assert_eq!(b.cursor, 2);
    b.clear_for_next(1u32.into());
    assert_eq!(b.cursor, MIDDLE);
}


use crate::holdem::{pots, SEATS};

fn levels(committed: [u32; SEATS], folded: &[usize]) -> [Option<u32>; SEATS] {
    std::array::from_fn(|i| (!folded.contains(&i) && committed[i] > 0).then_some(committed[i]))
}

#[test]
fn layers_follow_the_live_stacks_and_folded_chips_stay_in() {
    let committed = [100, 300, 700, 700, 50, 0];
    let pots = pots::build(&committed, &levels(committed, &[4]));
    let amounts: Vec<u32> = pots.iter().map(|p| p.amount).collect();
    assert_eq!(amounts, [450, 600, 800]);
    assert_eq!(pots[0].eligible, [true, true, true, true, false, false]);
    assert_eq!(pots[2].eligible, [false, false, true, true, false, false]);
}

#[test]
fn folded_chips_above_the_top_level_go_to_the_last_pot() {
    let committed = [10, 5, 8, 0, 0, 0];
    let pots = pots::build(&committed, &levels(committed, &[0]));
    assert_eq!(pots.iter().map(|p| p.amount).collect::<Vec<_>>(), [15, 8]);
}

#[test]
fn only_a_live_seat_gets_an_uncalled_part_back() {
    let live = [true; SEATS];
    assert_eq!(pots::uncalled(&[500, 200, 200, 0, 0, 0], &live), Some((0, 300)));
    assert_eq!(pots::uncalled(&[500, 500, 200, 0, 0, 0], &live), None);
    assert_eq!(pots::uncalled(&[500, 200, 0, 0, 0, 0], &[false; SEATS]), None);
}

#[test]
fn odd_chips_go_one_each_in_the_order_given() {
    let mut won = [0; SEATS];
    pots::split(11, &[5, 0, 2], &mut won);
    assert_eq!(won, [4, 0, 3, 0, 0, 4]);
}

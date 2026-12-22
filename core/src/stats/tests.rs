use super::*;
use crate::{
    blackjack as rules,
    hands::Seat,
    holdem::{HandEnd, Spot, Street, Taken, SEATS},
};

/// A card of this rank (1 = ace) in this suit.
fn c(rank: u8, suit: u8) -> Card {
    Card(suit * 13 + rank - 1)
}

fn seat() -> Seat {
    Seat { chips: 1000, ..Seat::default() }
}

/// A bet of 25 on these cards (by rank), already out of the purse.
fn set_up(dealer: &[u8], mine: &[u8]) -> Seat {
    let ranks = |r: &[u8]| r.iter().map(|r| r - 1).collect::<Vec<u8>>();
    let mut s = seat();
    s.chips -= 25;
    rules::set_up(&mut s, Stake::Shells(25), &ranks(dealer), &[&ranks(mine)]);
    s
}

fn ask(s: &mut Seat) {
    s.table.round.as_mut().unwrap().asks = true;
}

/// Counted as real shells; what was put down and came back is what the purse
/// (1,000 before the bet) gained.
fn counted(s: &Seat) -> Twentyone {
    let round = s.table.round.as_ref().unwrap();
    let mut t = Twentyone::default();
    t.count(round, true);
    assert_eq!(i64::from(t.back.up_to_u32()) - i64::from(t.put.up_to_u32()), round.gain().shells);
    assert_eq!(i64::from(s.chips) - 1000, round.gain().shells);
    assert_eq!(t.won + t.pushed + t.lost + t.surrendered, t.hands);
    t
}

#[test]
fn each_way_a_hand_ends() {
    for (dealer, mine, won, pushed, lost) in [([10, 7], [10, 8], 1, 0, 0), ([10, 8], [10, 8], 0, 1, 0), ([10, 9], [10, 8], 0, 0, 1)] {
        let mut s = set_up(&dealer, &mine);
        rules::stand(&mut s);
        let t = counted(&s);
        assert_eq!((t.rounds, t.hands, t.won, t.pushed, t.lost, t.put.up_to_u32()), (1, 1, won, pushed, lost, 25));
        assert_eq!((t.up[9], t.dealt.iter().sum::<u64>(), t.dealt[7]), (1, 2, 1));
    }
    let mut s = set_up(&[10, 7], &[1, 13]);
    rules::stand(&mut s);
    let t = counted(&s);
    assert_eq!((t.won, t.blackjacks, t.back.up_to_u32()), (1, 1, 62));
    let mut s = set_up(&[1, 13], &[10, 8]);
    rules::stand(&mut s);
    assert_eq!(counted(&s).walrus_blackjacks, 1);
    let mut s = set_up(&[10, 7], &[10, 6, 13]);
    rules::stand(&mut s);
    let t = counted(&s);
    assert_eq!((t.lost, t.busts, t.dealt[5], t.dealt[12]), (1, 1, 1, 1));
    let mut s = set_up(&[10, 6, 13], &[10, 8]);
    rules::stand(&mut s);
    let t = counted(&s);
    assert_eq!((t.won, t.walrus_busts), (1, 1));
}

#[test]
fn surrender_insurance_and_even_money() {
    let mut s = set_up(&[10, 9], &[10, 6]);
    rules::surrender(&mut s);
    let t = counted(&s);
    assert_eq!((t.surrendered, t.lost, t.put.up_to_u32(), t.back.up_to_u32()), (1, 0, 25, 13));

    // Insurance won: the Walrus had it.
    let mut s = set_up(&[1, 13], &[10, 8]);
    ask(&mut s);
    rules::insure(&mut s);
    let t = counted(&s);
    assert_eq!((t.insured, t.insured_won, t.lost, t.put.up_to_u32(), t.back.up_to_u32()), (1, 1, 1, 37, 36));

    // And lost: no ten under the ace.
    let mut s = set_up(&[1, 7], &[10, 9]);
    ask(&mut s);
    rules::insure(&mut s);
    rules::stand(&mut s);
    let t = counted(&s);
    assert_eq!((t.insured, t.insured_won, t.won, t.put.up_to_u32(), t.back.up_to_u32()), (1, 0, 1, 37, 50));

    let mut s = set_up(&[1, 13], &[1, 12]);
    ask(&mut s);
    rules::even_money(&mut s);
    let t = counted(&s);
    assert_eq!((t.won, t.blackjacks, t.walrus_blackjacks, t.put.up_to_u32(), t.back.up_to_u32()), (1, 1, 1, 25, 50));
}

#[test]
fn doubles_splits_and_every_round_adds_up() {
    let mut all = Twentyone::default();
    for seed in 1..600u64 {
        let mut s = seat();
        s.table = rules::Table::shuffled(seed);
        rules::deal(&mut s, Stake::Shells(25), || seed).unwrap();
        for step in 0..40 {
            let Some(round) = &s.table.round else { break };
            if round.over() && !round.asks {
                break;
            }
            if round.asks {
                rules::decline(&mut s);
            } else if rules::can_split(&s) {
                rules::split(&mut s);
            } else if rules::can_double(&s) && (seed + step) % 2 == 0 {
                rules::double(&mut s);
            } else {
                rules::stand(&mut s);
            }
        }
        let one = counted(&s);
        assert_eq!(one.splits + 1, one.hands);
        all.add(&one);
    }
    assert_eq!(all.rounds, 599);
    assert!(all.splits > 0 && all.doubles_won > 0 && all.doubles_lost > 0);
}

#[test]
fn what_is_not_over_or_not_real() {
    let mut t = Twentyone::default();
    let s = set_up(&[10, 7], &[10, 6]);
    t.count(s.table.round.as_ref().unwrap(), true);
    assert_eq!(t, Twentyone::default());
    // A treat: its hands and cards count, no shells.
    let mut s = seat();
    rules::set_up(&mut s, Stake::Sardine, &[9, 6], &[&[9, 7]]);
    rules::stand(&mut s);
    t.count(s.table.round.as_ref().unwrap(), true);
    assert_eq!((t.hands, t.put.up_to_u32(), t.back.up_to_u32()), (1, 0, 0));
    let mut s = set_up(&[10, 7], &[10, 8]);
    rules::stand(&mut s);
    t.count(s.table.round.as_ref().unwrap(), false);
    assert_eq!((t.hands, t.put.up_to_u32(), t.back.up_to_u32()), (2, 0, 0));
}

/// A finished table: seat 0 is mine.
fn view(board: &[Card], others: &[(&[Card], bool)], won: u32, winners: &[usize]) -> TableView {
    let mut seats = vec![Spot { out: true, ..Spot::default() }; SEATS];
    seats[0] = Spot::default();
    for (i, &(cards, folded)) in others.iter().enumerate() {
        seats[i + 1] = Spot { cards: cards.to_vec(), folded, ..Spot::default() };
    }
    let mut all = vec![0; SEATS];
    all[0] = won;
    let end = HandEnd { pots: vec![Taken { amount: 100, winners: winners.to_vec() }], won: all, ..HandEnd::default() };
    TableView { hand: 1, step: 9, street: Street::River, button: 0, blinds: (10, 20), level: 0, board: board.to_vec(), pots: vec![100], bet: 0, turn: None, seats, end: Some(end) }
}

fn mine(a: Card, b: Card) -> Mine {
    Mine { seat: 0, cards: vec![a, b], ..Mine::default() }
}

#[test]
fn made_quiet_and_all_in_hands() {
    let board = [c(2, 0), c(7, 1), c(9, 2), c(3, 3), c(4, 0)];
    let aces = mine(c(1, 0), c(1, 1));
    let kings = [c(13, 0), c(13, 1)];
    let mut h = Holdem::default();
    // Everyone folded before the flop.
    h.count(&view(&[], &[(&[], true)], 30, &[0]), &aces, None);
    assert_eq!((h.hands, h.quiet_won, h.showdowns_won, h.pairs, h.suited, h.made), (1, 1, 0, 1, 0, [0; 9]));
    // A showdown, betting to the end: a pair, no all-in.
    h.count(&view(&board, &[(&kings, false)], 100, &[0]), &aces, None);
    assert_eq!((h.showdowns_won, h.made[1], h.all_ins), (1, 1, 0));
    // All in on the turn, two outs against: a shared count of the main pot.
    h.count(&view(&board, &[(&kings, false)], 50, &[0, 1]), &aces, Some(4));
    assert_eq!((h.all_ins, h.expected, h.got, h.made[1]), (1, 955, 500, 2));
    // Stopped on the river, or folded: not an all-in of mine.
    h.count(&view(&board, &[(&kings, false)], 0, &[1]), &aces, Some(5));
    let mut folded = view(&board, &[(&kings, false), (&kings, false)], 0, &[1]);
    folded.seats[0].folded = true;
    h.count(&folded, &mine(c(12, 2), c(11, 2)), Some(0));
    assert_eq!((h.hands, h.all_ins, h.suited, h.made[1]), (5, 1, 1, 3));
    // Not dealt in, or not over.
    let mut out = view(&board, &[], 0, &[1]);
    out.seats[0].out = true;
    h.count(&out, &aces, None);
    out.seats[0].out = false;
    out.end = None;
    h.count(&out, &aces, None);
    assert_eq!(h.hands, 5);
}

#[test]
fn two_pcs_add_up() {
    let mut a = Stats { since: 50, ..Stats::default() };
    a.result("chess", false, Some(true));
    a.roll(&[1, 6, 6]);
    a.twentyone.pot.hands = u64::MAX;
    let mut b = Stats { since: 20, ..Stats::default() };
    b.result("chess", false, None);
    b.result("dice", true, Some(false));
    b.twentyone.pot.hands = 2;
    b.twentyone.solo.put = 7u32.into();
    b.holdem.friends.made[8] = 1;
    a.add(&b);
    a.add(&Stats::default());
    assert_eq!((a.since, a.dice, a.twentyone.pot.hands, a.twentyone.solo.put.up_to_u32(), a.holdem.friends.made[8]), (20, [1, 0, 0, 0, 0, 2], u64::MAX, 7, 1));
    assert_eq!(a.games["chess"].friends, Results { won: 1, drawn: 1, lost: 0 });
    assert_eq!(a.games["dice"].solo.lost, 1);
    assert_eq!(serde_json::from_str::<Stats>("{}").unwrap(), Stats::default());
}

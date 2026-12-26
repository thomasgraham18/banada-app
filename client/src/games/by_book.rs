//! A little pay for playing Igloo 21 by the book: the first good hands for
//! shells of each day share a quarter of an hour of an ordinary village's work.
//! It follows the days played at the table, never the bet or the player's own
//! village, so that someone who only plays cards gets on too. The cards know
//! nothing of it.

use banada_core::{
    blackjack::{Round, Stake},
    shells::Shells,
};
use serde::{Deserialize, Serialize};

use super::{economy, save::IglooSave};

/// Hands paid a day, and what all of them come to together.
pub const HANDS_A_DAY: u32 = 60;
pub const DAY_MINUTES: u32 = 15;

/// What an ordinary village makes in a day, as a power of ten, after so many
/// days: daily regular play in `cargo economy`, straight in between.
const VILLAGE_DAY: [(f64, f64); 7] = [(1.0, 5.6), (3.0, 8.4), (7.0, 11.2), (14.0, 13.8), (30.0, 17.0), (60.0, 22.3), (365.0, 72.2)];

/// In the save, so that a hand left in the middle is still judged as a whole.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ByBook {
    /// Days with a paid hand, and the last of them (`IglooSave::day`).
    pub days: u32,
    last: Option<u32>,
    /// The solo table's hand, by place: were all its moves by the book? `None`:
    /// no move yet.
    places: [Option<bool>; 3],
    /// The friends' table: the round, and what was picked at each beat. A
    /// second pick for a beat replaces the first.
    round: u64,
    picks: Vec<(u32, bool)>,
    /// What the solo table's last hand was paid, already in the purse.
    pub paid: Shells,
    /// The last paid round of the friends' table, and what it was paid.
    pub seat: (u64, Shells),
}

/// A choice at the solo table, for the place it was made at. `moved`: more
/// than an answer to insurance or even money.
pub fn chose(save: &mut IglooSave, place: usize, right: bool, moved: bool) {
    if let Some(so_far) = save.by_book.places.get_mut(place) {
        if moved || !right {
            *so_far = Some(right && *so_far != Some(false));
        }
    }
}

/// Mr. Walrus was asked about the hand at this place: it isn't paid for,
/// whatever is played after.
pub fn asked(save: &mut IglooSave, place: usize) {
    if let Some(so_far) = save.by_book.places.get_mut(place) {
        *so_far = Some(false);
    }
}

/// The same at the friends' table, for my hand of this round.
pub fn asked_at_table(save: &mut IglooSave, round: u64) {
    // A beat no pick has, so that none takes its place.
    picked(save, round, u32::MAX, false, true);
}

/// New cards at the solo table.
pub fn dealt(save: &mut IglooSave) {
    (save.by_book.places, save.by_book.paid) = ([None; 3], Shells::ZERO);
}

/// The solo table has just ended: its good hands are paid, once. Returns the
/// shells that came in.
pub fn table_over(save: &mut IglooSave) -> Shells {
    let places = std::mem::take(&mut save.by_book.places);
    let good = save.table.rounds().zip(places).filter(|(r, p)| for_shells(r) && *p == Some(true)).count();
    save.by_book.paid = pay(save, good as u32);
    save.by_book.paid
}

fn for_shells(round: &Round) -> bool {
    matches!(round.stake, Stake::Shells(n) if n > 0)
}

/// A pick at the friends' table.
pub fn picked(save: &mut IglooSave, round: u64, beat: u32, right: bool, moved: bool) {
    let book = &mut save.by_book;
    if book.round != round {
        (book.round, book.picks) = (round, Vec::new());
    }
    book.picks.retain(|p| p.0 != beat);
    if moved || !right {
        book.picks.push((beat, right));
    }
}

/// That round ended with shells of mine on it.
pub fn round_over(save: &mut IglooSave, round: u64) -> Shells {
    if save.by_book.round != round {
        return Shells::ZERO;
    }
    let picks = std::mem::take(&mut save.by_book.picks);
    let paid = pay(save, u32::from(!picks.is_empty() && picks.iter().all(|p| p.1)));
    if paid > Shells::ZERO {
        save.by_book.seat = (round, paid);
    }
    paid
}

fn pay(save: &mut IglooSave, hands: u32) -> Shells {
    let hands = hands.min(HANDS_A_DAY.saturating_sub(save.today.book_hands));
    if hands == 0 {
        return Shells::ZERO;
    }
    if save.by_book.last.replace(save.day) != Some(save.day) {
        save.by_book.days = save.by_book.days.saturating_add(1);
    }
    save.today.book_hands += hands;
    let before = save.shells;
    economy::earn(save, a_hand(save.by_book.days).times(hands.into()));
    let given = save.shells.saturating_sub(before);
    save.today.book_shells += given;
    given
}

/// One good hand on the player's `day`-th day at the table.
pub fn a_hand(day: u32) -> Shells {
    let day = f64::from(day.max(1));
    let i = VILLAGE_DAY.windows(2).position(|w| day <= w[1].0).unwrap_or(VILLAGE_DAY.len() - 2);
    let ((a, from), (b, to)) = (VILLAGE_DAY[i], VILLAGE_DAY[i + 1]);
    let made = from + (to - from) * (day - a) / (b - a);
    let share = f64::from(DAY_MINUTES) / f64::from(24 * 60 * HANDS_A_DAY);
    ten_to(made + share.log10())
}

/// Ten to this, to six figures. A purse holds no more than `Shells::PURSE`.
fn ten_to(power: f64) -> Shells {
    let power = power.clamp(0.0, 75.0);
    let digits = 10f64.powf(power.fract()) * 1e6;
    Shells::pow10(power as u32).times(digits as u64).div_rem(1_000_000).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{blackjack as rules, save::Held, stats};
    use banada_core::{
        blackjack::Hand,
        table::{Answer, Chair, Phase, Settled},
    };

    fn save() -> IglooSave {
        IglooSave { shells: Shells::pow10(6), day: 1, ..Default::default() }
    }

    /// Nineteen against a six: stood on (by the book) or hit.
    fn nineteen(s: &mut IglooSave, stand: bool) {
        let before = s.table.clone();
        rules::set_up(s, Stake::Shells(5), &[5, 24], &[&[8, 22]]);
        dealt(s);
        chose(s, 0, stand, true);
        if stand { rules::stand(s) } else { while s.table.playing() { rules::hit(s) } }
        stats::solo21(s, &before);
    }

    #[test]
    fn a_good_hand_is_paid_once_and_a_bad_one_never() {
        let mut s = save();
        nineteen(&mut s, false);
        assert_eq!((s.today.book_hands, s.by_book.paid), (0, Shells::ZERO));
        nineteen(&mut s, true);
        assert_eq!((s.today.book_hands, s.by_book.days, s.by_book.paid), (1, 1, a_hand(1)));
        let (had, table) = (s.shells, s.table.clone());
        stats::solo21(&mut s, &table);
        assert!(table_over(&mut s).is_zero());
        assert_eq!(s.shells, had);
    }

    #[test]
    fn a_day_pays_sixty_hands_and_the_next_day_pays_more() {
        let mut s = save();
        (0..HANDS_A_DAY + 5).for_each(|_| nineteen(&mut s, true));
        assert_eq!((s.today.book_hands, s.today.book_shells), (HANDS_A_DAY, a_hand(1).times(HANDS_A_DAY.into())));
        economy::opened(&mut s, 9);
        nineteen(&mut s, true);
        // The second day at the table, whatever the date.
        assert_eq!((s.today.book_hands, s.by_book.days, s.by_book.paid), (1, 2, a_hand(2)));
        assert!(a_hand(2) > a_hand(1));
    }

    #[test]
    fn one_wrong_move_or_insurance_spoils_only_its_own_place() {
        let mut s = save();
        chose(&mut s, 0, true, true);
        chose(&mut s, 0, false, true);
        chose(&mut s, 0, true, true);
        chose(&mut s, 1, false, false);
        chose(&mut s, 1, true, true);
        chose(&mut s, 2, true, false);
        assert_eq!(s.by_book.places, [Some(false), Some(false), None], "no thanks alone is no move");
        chose(&mut s, 2, true, true);
        assert_eq!(s.by_book.places[2], Some(true));
    }

    #[test]
    fn a_hand_left_in_the_middle_is_still_judged() {
        let mut s = save();
        chose(&mut s, 0, false, true);
        let back: IglooSave = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.by_book, s.by_book);
    }

    #[test]
    fn a_hand_mr_walrus_was_asked_about_is_not_paid_alone_or_beside_others() {
        let mut s = save();
        asked(&mut s, 1);
        chose(&mut s, 0, true, true);
        chose(&mut s, 1, true, true);
        assert_eq!(s.by_book.places, [Some(true), Some(false), None], "only the one asked about");
        let back: IglooSave = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.by_book, s.by_book, "it holds over closing the app");
    }

    /// The friends' table at the end of round 7, with this many chips held.
    fn friends(s: &mut IglooSave, chips: u32) {
        let held = Held { round: 7, shells: chips, unit: Shells::from(1u32), halves: 0 };
        let mut hand = Hand { cards: vec![], doubled: false, done: true, outcome: None };
        hand.cards = [8u8, 22].map(banada_core::blackjack::Card).to_vec();
        hand.outcome = Some(banada_core::blackjack::Outcome::Win);
        let chair = Chair { you: true, past_bet: 10, fun: chips == 0, hands: vec![hand], ..Default::default() };
        let answer = Answer {
            phase: Phase::Betting,
            round: 8,
            me: Some(0),
            seats: vec![chair],
            walrus: [5u8, 24].map(banada_core::blackjack::Card).to_vec(),
            over: true,
            owed: vec![Settled { round: 7, staked: chips, back: chips, bonus: false, at: 0, staked_halves: 0, back_halves: 0 }],
            ..Default::default()
        };
        stats::friends21(s, &answer, Some(held));
    }

    #[test]
    fn the_friends_table_pays_a_good_round_once_and_nothing_for_fun() {
        let mut s = save();
        picked(&mut s, 7, 1, false, true);
        picked(&mut s, 7, 1, true, true);
        friends(&mut s, 10);
        assert_eq!((s.today.book_hands, s.shells), (1, Shells::pow10(6) + a_hand(1)), "the changed pick counts");
        assert_eq!(s.by_book.seat, (7, a_hand(1)), "what the table shows");
        friends(&mut s, 10);
        assert_eq!(s.today.book_hands, 1);
        for (chips, right) in [(0, true), (10, false)] {
            let mut s = save();
            picked(&mut s, 7, 1, right, true);
            friends(&mut s, chips);
            assert_eq!(s.today.book_hands, 0);
        }
    }

    #[test]
    fn asking_mr_walrus_at_the_friends_table_leaves_that_round_unpaid() {
        let mut s = save();
        asked_at_table(&mut s, 7);
        picked(&mut s, 7, 1, true, true);
        friends(&mut s, 10);
        assert_eq!((s.today.book_hands, s.shells), (0, Shells::pow10(6)));
    }

    #[test]
    fn a_days_pay_is_a_quarter_hour_of_an_ordinary_village() {
        for (day, power) in VILLAGE_DAY {
            let all = a_hand(day as u32).times(HANDS_A_DAY.into()).roughly();
            let want = 10f64.powf(power) / 96.0;
            assert!((all / want - 1.0).abs() < 0.02, "day {day}: {all} for {want}");
        }
        (1..2_000).for_each(|d| assert!(a_hand(d + 1) >= a_hand(d)));
        assert!(a_hand(u32::MAX) <= Shells::PURSE);
    }
}

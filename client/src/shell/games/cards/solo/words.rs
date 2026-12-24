//! What solo's table says about money: under the moves and over a result.

use banada_core::blackjack::Table;

use super::super::*;
use crate::shell::games::full_table as ft;

/// What the cards of a solo table pay, for the words.
pub(in crate::shell::games) fn worth(money: Money, n: u64) -> String {
    money.short(u32::try_from(n).unwrap_or(u32::MAX))
}

/// What Double, Split and Surrender say under their names, in the drawing's
/// words: what each costs or gives back.
pub(in crate::shell::games) fn move_words(stake: Stake, money: Money) -> [String; 3] {
    let once = stake_short(stake, 1, money);
    let back = match stake {
        // What the rules take, taken from the bet.
        Stake::Shells(n) => format!(
            "get {} back",
            money.short(n - if_it_ends(stake, Outcome::Surrender).shells.unsigned_abs() as u32)
        ),
        _ => String::new(),
    };
    [
        format!("bet {once} more, one card"),
        format!("{once} more, two hands"),
        back,
    ]
}

/// The headline, the sentence under it and how it went, for the whole table.
pub(in crate::shell::games) fn result_of(
    table: &Table,
    money: Money,
) -> (String, String, ft::labels::Tone) {
    use ft::labels::Tone;
    let Some(first) = table.round.as_ref() else {
        return (String::new(), String::new(), Tone::Even);
    };
    let dealer = rules::total(&first.dealer).0;
    let gain: Gain = table.hand_gain();
    let net = gain.shells + gain.sardines + gain.salmon;
    let tone = match () {
        _ if net > 0 => Tone::Win,
        _ if net < 0 => Tone::Lose,
        _ => Tone::Even,
    };
    let sides: u64 = table
        .rounds()
        .flat_map(|r| &r.sides)
        .map(|s| u64::from(s.chips) * u64::from(s.pays))
        .sum();
    let hands: Vec<_> = table.rounds().flat_map(|r| &r.hands).collect();
    let (title, mut sentence) = if hands.len() == 1 {
        let (title, mut sentence) = headline_words(first, money);
        if hands[0].outcome == Some(Outcome::Push) {
            let rest = result_lines(first, money).split_off(1);
            sentence = std::iter::once(format!("Both have {dealer}."))
                .chain(rest)
                .collect::<Vec<_>>()
                .join(" ");
        }
        (title, sentence)
    } else {
        let count = |want: &[Outcome]| {
            hands
                .iter()
                .filter(|h| h.outcome.is_some_and(|o| want.contains(&o)))
                .count()
        };
        let won = count(&[Outcome::Win, Outcome::Blackjack, Outcome::EvenMoney]);
        let lost = count(&[Outcome::Lose, Outcome::Bust, Outcome::Surrender]);
        let even = count(&[Outcome::Push]);
        let title = match () {
            _ if net > 0 && gain.shells != 0 => {
                format!("You win {}", worth(money, gain.shells.unsigned_abs()))
            }
            _ if net > 0 => format!("You win {}", amount_of(gain, money)),
            _ if net < 0 => "Walrus wins".to_owned(),
            _ => "Even".to_owned(),
        };
        let mut sentence = format!(
            "He has {dealer}. {won} {} won, {lost} lost",
            if won == 1 { "hand" } else { "hands" }
        );
        if even > 0 {
            sentence.push_str(&format!(", {even} even"));
        }
        sentence.push('.');
        // What insurance paid and lost at all the places.
        let (mut paid, mut kept) = (0, 0);
        for r in table.rounds().filter(|r| r.insured > 0) {
            if rules::natural(&r.dealer) {
                paid += insurance_pays(r.stake, r.insured);
            } else {
                kept += r.insured;
            }
        }
        if paid > 0 {
            sentence.push_str(&format!(" Insurance paid {}.", money.named(paid)));
        }
        if kept > 0 {
            sentence.push_str(&format!(" Insurance lost {}.", money.named(kept)));
        }
        (title, sentence)
    };
    if sides > 0 {
        sentence.push_str(&format!(" Your side bets won {}.", worth(money, sides)));
    }
    (title, sentence, tone)
}

//! The hands of the day in words: names listed, places, and what somebody did
//! with a hand, built from the plays the site recorded.

use banada_core::{
    blackjack::{self as rules, Card},
    hands::{Play, Played},
};

/// "Sam", "Sam and Jo", "Sam, Jo and Kim".
pub(super) fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// "a 4", "an ace".
fn a_card(card: Card) -> String {
    match card.face() {
        "A" => "an ace".into(),
        "J" => "a jack".into(),
        "Q" => "a queen".into(),
        "K" => "a king".into(),
        n @ "8" => format!("an {n}"),
        n => format!("a {n}"),
    }
}

/// What somebody did with a hand, to follow their name: "hit, got a 4 for 20".
pub(super) fn did(played: &Played) -> String {
    let round = &played.round;
    let made = |play| played.moves.iter().any(|m| m.play == play);
    if made(Play::EvenMoney) {
        return "took even money".into();
    }
    if made(Play::Surrender) {
        return "surrendered".into();
    }
    let split = round.hands.len() > 1;
    let drew = |p: &Play| matches!(p, Play::Hit | Play::Double);
    // Nothing was theirs to decide.
    let decided = played.moves.iter().any(|m| !matches!(m.play, Play::Insure | Play::Decline));
    let parts: Vec<String> = round
        .hands
        .iter()
        .enumerate()
        .map(|(i, hand)| {
            let total = hand.total();
            let moves = || played.moves.iter().filter(move |m| m.hand == i && drew(&m.play));
            let cards: Vec<String> = moves().flat_map(|m| &m.cards).map(|c| a_card(*c)).collect();
            if cards.is_empty() {
                return match () {
                    _ if !decided && rules::natural(&hand.cards) => "had blackjack".into(),
                    _ if !decided && rules::natural(&round.dealer) => "lost to his blackjack".into(),
                    _ => format!("stood on {total}"),
                };
            }
            let how = if moves().any(|m| m.play == Play::Double) { "doubled" } else { "hit" };
            let cards = listed(&cards);
            if total > 21 { format!("{how}, got {cards} and went over ({total})") } else { format!("{how}, got {cards} for {total}") }
        })
        .collect();
    let mut words = parts.join("; ");
    if split {
        words = format!("split: {words}");
    }
    if made(Play::Insure) {
        words = format!("took insurance, {words}");
    }
    words
}

/// Your place among `of`, as a sentence starts: "Second of four".
pub(super) fn place_of(place: usize, of: usize) -> String {
    const PLACES: [&str; 10] = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth", "Ninth", "Tenth"];
    const COUNTS: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let spot = PLACES.get(place.wrapping_sub(1)).map_or_else(|| ordinal(place), |w| (*w).to_owned());
    let all = COUNTS.get(of.wrapping_sub(1)).map_or_else(|| of.to_string(), |w| (*w).to_owned());
    format!("{spot} of {all}")
}

/// "11th", "22nd".
fn ordinal(n: usize) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

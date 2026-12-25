//! The hands by name, and how one is said in a sentence.

/// The hands, best first.
pub const HANDS: [&str; 9] = ["Straight flush", "Four of a kind", "Full house", "Flush", "Straight", "Three of a kind", "Two pair", "Pair", "High card"];

/// Which place in `HANDS` a hand's words belong to.
pub fn category(words: &str) -> Option<usize> {
    // "Straight flush" stands before "Straight".
    HANDS.iter().position(|h| words.starts_with(h))
}

/// A hand as it is said in a sentence: "kings and nines", "a pair of nines".
pub fn phrase(words: &str) -> String {
    let (kind, rest) = words.split_once(", ").unwrap_or((words, ""));
    match kind {
        "Two pair" => rest.to_owned(),
        "Three of a kind" => format!("three {rest}"),
        "Four of a kind" => format!("four {rest}"),
        "Full house" => format!("a full house, {rest}"),
        "Flush" => format!("a flush in {rest}"),
        "Straight" => format!("a straight, {rest}"),
        "Straight flush" => format!("a straight flush, {rest}"),
        "High card" => format!("{rest} high"),
        _ => match words.strip_prefix("Pair of ") {
            Some(rank) => format!("a pair of {rank}"),
            None => words.to_owned(),
        },
    }
}

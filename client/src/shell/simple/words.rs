//! Every word Mr. Walrus says in the simple Banada, in one place (the owner
//! may still change them). A line break is where the drawing breaks it.

use std::time::Duration;

pub const WHO: &str = "Mr. Walrus";
/// The first screen.
pub const FIRST: &str = "\u{201c}Minecraft\u{2019}s that way.\nWhen you\u{2019}re bored,\nsomebody\u{2019}s stuck in this ice.\u{201d}";
pub const WHO_IS_IT: &str = "Who is it?";
/// Asked about the ice outside a download.
pub const PRESSED: &str = "\u{201c}No idea. It blinked\nat me on Tuesday.\u{201d}";
pub const OFFER: &str = "A pet, a village and games with friends.";
/// Under the offer while something downloads.
pub const CARRIES_ON: &str = "Your download carries on.";
pub const CRACK: &str = "Crack the ice";
pub const NOT_NOW: &str = "Not now";

/// During the first download: how long it takes, in words.
pub fn downloading(left: Option<Duration>) -> String {
    let first = match left.map(minutes) {
        Some(1) => "One minute.".to_owned(),
        Some(n) => format!("{} minutes.", number(n)),
        None => "This takes a while.".to_owned(),
    };
    format!("\u{201c}{first}\nThat\u{2019}s one block of ice,\nif you\u{2019}re any good.\u{201d}")
}

/// The lights came on for a new buddy.
pub fn reveal(name: &str) -> String {
    format!("\u{201c}{name}. Fine.\nThat\u{2019}s the\npower back.\u{201d}")
}

/// And for one that was put away.
pub fn welcome_back(name: &str) -> String {
    format!("\u{201c}{name} kept\nyour seat\nwarm.\u{201d}")
}

pub fn bring_back(name: &str) -> String {
    format!("Bring {name} back")
}

/// Whole minutes, rounded up, at least one.
pub fn minutes(left: Duration) -> u64 {
    left.as_secs().div_ceil(60).max(1)
}

/// A count in words, up to sixty; digits beyond that.
fn number(n: u64) -> String {
    const ONES: [&str; 20] = [
        "Zero",
        "One",
        "Two",
        "Three",
        "Four",
        "Five",
        "Six",
        "Seven",
        "Eight",
        "Nine",
        "Ten",
        "Eleven",
        "Twelve",
        "Thirteen",
        "Fourteen",
        "Fifteen",
        "Sixteen",
        "Seventeen",
        "Eighteen",
        "Nineteen",
    ];
    const TENS: [&str; 5] = ["Twenty", "Thirty", "Forty", "Fifty", "Sixty"];
    match n {
        0..=19 => ONES[n as usize].to_owned(),
        20..=60 if n.is_multiple_of(10) => TENS[n as usize / 10 - 2].to_owned(),
        21..=59 => format!(
            "{}-{}",
            TENS[n as usize / 10 - 2],
            ONES[n as usize % 10].to_lowercase()
        ),
        _ => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_is_said_in_words() {
        let said = |s| downloading(Some(Duration::from_secs(s)));
        assert!(said(230).contains("Four minutes."), "{}", said(230));
        assert!(said(20).contains("One minute."));
        assert!(said(25 * 60).contains("Twenty-five minutes."));
        assert!(downloading(None).contains("This takes a while."));
        assert_eq!(number(75), "75");
    }
}

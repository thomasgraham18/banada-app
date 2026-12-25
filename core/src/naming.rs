//! A name a player types for a buddy: which letters it may have, and whether
//! it is one friends should have to read. The app asks while it is typed and
//! the site asks again, because an app can be passed by.
//!
//! The words come from `rustrict` (MIT or Apache-2.0), which also reads
//! swapped letters and letters set apart. It is strict: a few harmless names
//! (Fanny, Poop) are refused too. A word written backwards gets through.

use rustrict::{Censor, Type};

use crate::buddy::{Buddy, NAME_CHARS};

/// Harmless names the filter takes for something else.
const FINE: [&str; 5] = ["shiitake", "matsushita", "pussy willow", "cummings", "peniston"];
/// Words it lets through on their own.
const ALSO: [&str; 3] = ["heil", "negro", "epstein"];
/// Slurs it lets through on their own, every letter moved 13 on: the repo is
/// public. Only as a whole word, or one with an s, so names that merely hold
/// one pass.
const SLURS: [&str; 33] = [
    "nob", "obbat", "puvax", "puvaxv", "puvaxl", "pbbyvr", "qntb", "tbbx", "tbbxl", "tbroory", "tbrevat",
    "tbyyvjbt", "tlccb", "unysoerrq", "wnc", "zratryr", "zbat", "zbatbybvq", "avc", "cnrqb", "crqb", "cvxrl",
    "cbynpx", "cbbs", "erqfxva", "fnzob", "gnvt", "juvttre", "juvtre", "jvttre", "jbt", "jbc", "gjng",
];

/// Is `word` one of `SLURS`?
fn slur(word: &str) -> bool {
    let moved: String = word.chars().map(|c| if c.is_ascii_lowercase() { ((c as u8 - b'a' + 13) % 26 + b'a') as char } else { c }).collect();
    // The s of a plural, moved on too.
    SLURS.iter().any(|w| moved == *w || moved.strip_suffix('f') == Some(w))
}

/// What stays of `text` while it is typed: letters the neon sign can write,
/// spaces and `' . -`, at most `NAME_CHARS`. No digits.
pub fn typed(text: &str) -> String {
    let fits = |c: &char| matches!(c, ' ' | '\'' | '.' | '-') || (c.is_alphabetic() && *c <= '\u{17f}' && !matches!(c, 'ª' | 'º'));
    // No space in front, and one at a time.
    let mut space = true;
    text.chars()
        .map(|c| if c == '\u{2019}' { '\'' } else { c })
        .filter(fits)
        .filter(|&c| !(std::mem::replace(&mut space, c == ' ') && c == ' '))
        .take(NAME_CHARS)
        .collect()
}

/// Is `name` a swear word, a slur, or close to one?
pub fn refused(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    if FINE.contains(&low.as_str()) {
        return false;
    }
    // Letters that stand apart are read together too.
    let joined: String = low.chars().filter(|c| c.is_alphabetic()).collect();
    if ALSO.iter().any(|w| joined == *w || low.split(' ').any(|part| part == *w)) {
        return true;
    }
    if slur(&joined) || low.split(|c: char| !c.is_alphabetic()).any(slur) {
        return true;
    }
    let rude = Type::INAPPROPRIATE | (Type::PROFANE | Type::OFFENSIVE | Type::SEXUAL | Type::MEAN) & Type::MILD_OR_HIGHER;
    [name, &joined].iter().any(|text| Censor::from_str(text).analyze().is(rude))
}

/// For the site: `name`, or a harmless one in its place.
pub fn shown(name: String) -> String {
    if refused(&name) { Buddy::suggested_name(&name).to_owned() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rude_names_are_refused_however_they_are_written() {
        // Only the mild ones are spelled out here: the repo is public.
        for name in ["Crap", "C r a p", "C.rap", "Cr4p", "Dumbo", "Idiot", "Hitler", "Heil"] {
            assert!(refused(name), "{name}");
            assert!(!refused(&shown(name.to_owned())), "{name}");
        }
    }

    #[test]
    fn slurs_the_word_list_misses_are_refused() {
        for hidden in SLURS {
            let word: String = hidden.chars().map(|c| ((c as u8 - b'a' + 13) % 26 + b'a') as char).collect();
            let apart: String = word.chars().flat_map(|c| [c, ' ']).collect();
            for name in [word.clone(), word.to_uppercase(), format!("{word}s"), format!("Mr. {word}"), format!("{word}-Jr."), apart] {
                assert!(refused(&name), "{hidden}");
            }
        }
    }

    #[test]
    fn harmless_names_pass() {
        for name in ["Whopper", "Swoop", "Woppit", "Nipper", "Snip", "Chinkapin", "Jasper", "Dagobert", "Mongoose", "Poofy", "Taiga", "Wiggle", "Samba", "Waffles", "Scunthorpe", "Cockatoo", "Dickens", "Pussycat", "Shih Tzu", "Peacock", "Shiitake", "Zoë", "Captain O'Fig", "Mr. Whiskers", "Cummings", "Peniston"] {
            assert!(!refused(name), "{name}");
            assert_eq!(shown(name.to_owned()), name);
        }
    }

    #[test]
    fn only_what_the_sign_can_write_is_typed() {
        assert_eq!(typed("  Sir  Flaps 3\u{1F427}\n"), "Sir Flaps ");
        assert_eq!(typed("Zoë O\u{2019}Fig-Jr."), "Zoë O'Fig-Jr.");
        assert_eq!(typed("Marshmallow Man Junior").chars().count(), NAME_CHARS);
        assert_eq!(typed("Жук 7"), "");
    }
}

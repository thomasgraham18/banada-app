//! The words of Thaw & Order, and each game's names. Mr. Walrus is a very
//! serious judge reading out rulings: dry, short, about the play, never about
//! the person.
//!
//! A game adds its moments to `ruling`: three lines for each word, with
//! `{about}` (who it happened to), `{by}` (who did it) and `{n}`. The reader
//! sees "you" and "your" for their own name, so don't make a verb agree with
//! `{about}` or `{by}`: write "{by} beat {about}", not "{about} is out".

use banada_core::{rooms, talk};

/// The lines for a game's word; `None`: nobody here knows it, so nothing is
/// said.
pub fn ruling(game: &str, word: &str) -> Option<&'static [&'static str]> {
    match (game, word) {
        // Each game's own words go here, above the book's.
        ("board", "lodge_again") => Some(&[
            "{about} slept in {by}'s lodges {n} times. The court orders {about} to bring a pillow.",
            "Let the record show {n} visits by {about} to {by}'s lodges. Rent was due every time.",
            "In the matter of {by}'s lodges: {n} stays by {about}, none of them free.",
        ]),
        ("board", "comeback") => Some(&[
            "Guilty: {about}, of going nearly broke and winning anyway.",
            "Let the record show a win for {about}, from nearly nothing. The court has questions.",
            "The court finds {about} guilty of a comeback. The pebbles will be counted again.",
        ]),
        ("board", "no_ground") => Some(&[
            "The court finds {about} guilty of finishing with no ground at all.",
            "Let the record show that {about} went home owning nothing but the scarf.",
            "Guilty: {about}, of ending the night without a single spot.",
        ]),
        ("fourinarow", "missed_three") => Some(&[
            "The court finds {about} guilty of not looking. {by} thanks them.",
            "Guilty: {about}, of leaving the winning chute wide open.",
            "In the matter of {by} against {about}, the gap was in plain sight.",
        ]),
        ("fleet", "clean_sheet") => Some(&[
            "The court notes that {about} won without losing a single creature.",
            "Guilty: {about}, of hiding far too well.",
            "Let the record show a clean lake for {about}. The court is suspicious.",
        ]),
        ("cards", "one_card_left") => Some(&[
            "The court finds {about} guilty of holding one card too long.",
            "So close. The court has seen {about}'s last card and was not impressed.",
            "Let the record show one card in {about}'s hand. It stayed there.",
        ]),
        ("dice", "called_wrong") => Some(&[
            "The court finds {about} guilty of calling an honest bid a bluff.",
            "{about} cried Bluff. {by} was telling the truth. Case closed.",
            "Let the record show that {by} was honest, and {about} did not believe it.",
        ]),
        ("draw", "nobody_got_it") => Some(&[
            "The court has studied the drawing by {about} and also has no idea.",
            "Guilty: {about}, of art that nobody could identify.",
            "Exhibit A, drawn by {about}. The court cannot say what it is.",
        ]),
        ("chess", "quick_mate") => Some(&[
            "The court finds {about} guilty of losing in {n} moves. {by} is thanked for being brief.",
            "{by} against {about}: {n} moves. The court had not yet sat down.",
            "Guilty: {about}, of being mated by {by} in {n} moves. The clerk barely wrote it down.",
        ]),
        (_, talk::STREAK) => Some(&[
            "{by} beat {about} {n} times running. The court calls it a habit.",
            "Guilty: {about}, of losing to {by} {n} times in a row.",
            "In the matter of {by} against {about}, {n} straight. The court orders a rematch.",
        ]),
        (_, talk::DETHRONED) => Some(&[
            "{by} took {about}'s trophy. The court finds the theft entirely legal.",
            "Let the record show that {about}'s trophy now lives with {by}.",
            "The court relieves {about} of one trophy, effective at once. It goes to {by}.",
        ]),
        (_, talk::FIRST_WIN) => Some(&[
            "The court records a first win for {about}. No appeal.",
            "Guilty: {about}, of winning for the first time.",
            "Let the record show a win for {about}. Witnesses are still being questioned.",
        ]),
        _ => None,
    }
}

/// One of `lines`, the same one for a ruling's id every time, with the names
/// in (`None`: the reader). `None`: the line needs a `{by}` nobody gave.
pub fn fill(
    lines: &[&str],
    id: u64,
    about: Option<&str>,
    by: Option<Option<&str>>,
    n: u32,
) -> Option<String> {
    let mut text = lines
        .get((id % lines.len().max(1) as u64) as usize)?
        .to_string();
    for (hole, who) in [("{about}", Some(about)), ("{by}", by)] {
        if !text.contains(hole) {
            continue;
        }
        let who = who?;
        let owns = who.map_or_else(|| "your".to_owned(), |name| format!("{name}'s"));
        text = text
            .replace(&format!("{hole}'s"), &owns)
            .replace(hole, who.unwrap_or("you"));
    }
    let text = text.replace("{n}", &n.to_string());
    // "You" at the start of a sentence.
    Some(
        text.split(". ")
            .map(capitalised)
            .collect::<Vec<_>>()
            .join(". "),
    )
}

fn capitalised(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// Every game by its id: its title, the words for "at ...", and the line
/// under a friend who sits at its table.
const GAMES: [(&str, &str, &str, &str); 9] = [
    ("chess", "Chess", "chess", "At the chess table"),
    (
        "board",
        "The Walrus's Cut",
        "The Walrus's Cut",
        "At The Walrus's Cut",
    ),
    ("fourinarow", "Icefall", "Icefall", "At the Icefall table"),
    (
        "fleet",
        "Under the Ice",
        "Under the Ice",
        "Playing Under the Ice",
    ),
    (
        "dice",
        "Cold Bluff",
        "Cold Bluff",
        "At the Cold Bluff table",
    ),
    ("cards", "Whiteout", "Whiteout", "At the Whiteout table"),
    (
        "draw",
        "Snow Doodle",
        "Snow Doodle",
        "At the Snow Doodle table",
    ),
    ("holdem", "Igloo Hold'em", "Hold'em", "At the Hold'em table"),
    ("igloo21", "Igloo 21", "Igloo 21", "At the Igloo 21 table"),
];

/// A game's title; `None`: a game this build doesn't know.
pub fn title(game: &str) -> Option<&'static str> {
    let known = talk::night_game(game).and_then(rooms::kind).map(|k| k.name);
    known.or_else(|| GAMES.iter().find(|g| g.0 == game).map(|g| g.1))
}

/// As in "beat Sam at chess".
pub fn in_words(game: &str) -> Option<&'static str> {
    GAMES.iter().find(|g| g.0 == game).map(|g| g.2)
}

/// The line under a friend who sits at a table.
pub fn at_table(game: &str) -> &'static str {
    GAMES
        .iter()
        .find(|g| g.0 == game)
        .map_or("At a table", |g| g.3)
}

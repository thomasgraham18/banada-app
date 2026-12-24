//! What the buddy says when something is going on (small talk is in
//! `smalltalk`). Its temper picks the words, its mood what they are
//! about. Short and plain: the player must be able to act on them.
//!
//! In the texts: `{Packs}` "Two packs" or "A pack", `{them}` "them" or "it",
//! `{owner}` who runs the server, `{who}` and `{pal}` a friend and their buddy.

use banada_core::{
    buddy::{Buddy, Species, Temper},
    quiz::Answers,
};
use banada_ui::buddy::Dressed;

use super::Mood;

/// Its words for a mood in which something needs saying (small talk is in
/// `talk`). `pick` chooses among several; the caller keeps it for as long as
/// the mood lasts, so the words don't change while being read.
///
/// `visitor`: who came in, and their buddy's name (for `Mood::FriendIn`).
/// `answers` tint how it brings good news.
pub fn say(
    mood: Mood,
    d: &Dressed,
    owner: &str,
    pick: u32,
    visitor: (&str, &str),
    answers: Option<&Answers>,
) -> String {
    let lines = about(mood, d.buddy.temper);
    let line = match (mood, answers.and_then(Tone::of)) {
        // Not every time, so its temper still shows.
        (Mood::Update(_), Some(Tone::Dry)) if pick.is_multiple_of(3) => {
            "{Packs} came in. I've seen better boxes. Shall I carry {them} inside?"
        }
        (Mood::Update(_), Some(Tone::Thrilled)) if pick.is_multiple_of(3) => {
            "{Packs} came in! Best day ever! Shall I carry {them} inside?"
        }
        _ => lines[pick as usize % lines.len()],
    };
    let n = if let Mood::Update(n) = mood { n } else { 0 };
    line.replace("{Packs}", &packs(n))
        .replace("{them}", if n == 1 { "it" } else { "them" })
        .replace("{owner}", owner)
        .replace("{who}", visitor.0)
        .replace("{pal}", visitor.1)
}

fn about(mood: Mood, temper: Temper) -> &'static [&'static str] {
    use Temper::*;
    match mood {
        Mood::Update(_) => match temper {
            Sleepy => &[
                "{Packs} came in while I napped. Want me to carry {them} inside?",
                "{Packs} came in. I used {them} as a pillow. Shall I bring {them} in?",
                "Something landed on me. {Packs}! Want {them} inside?",
                "{Packs} came in. If you say yes, I'll get up. Promise.",
            ],
            Nosy => &[
                "{Packs} came in. Want me to carry {them} inside?",
                "{Packs} came in! I shook {them} a little. Shall we open {them}?",
                "{Packs} came in. I already read the label. Want {them} inside?",
                "Ooh, {owner} sent something! {Packs}. Shall I bring {them} in?",
            ],
            Brave => &[
                "{Packs} came in. I can carry {them} inside all by myself. Shall I?",
                "{Packs} came in. I guarded {them} for you. Bring {them} in?",
                "{Packs} came through the storm. So did I. Shall I carry {them} in?",
                "{Packs} came in. Heavy, but I'm heavier. Want {them} inside?",
            ],
            Chatty => &[
                "{Packs} came in! I've been waiting to tell you. Shall I carry {them} inside?",
                "Post! Post! {Packs} came in! Can I bring {them} inside? Can I?",
                "You'll never guess! {Packs} came in! Okay, I told you. Bring {them} in?",
                "{Packs} came in! {owner} thought of us! Shall I carry {them} in?",
            ],
            Gremlin => &[
                "{Packs} came in. I only chewed one corner. Want me to carry {them} inside?",
                "{Packs} came in. I didn't open {them}. Much. Bring {them} inside?",
                "{Packs} came in. Say yes before I start juggling. Carry {them} in?",
                "{Packs} came in. Dibs on the box. Shall I bring {them} in?",
            ],
        },
        Mood::Installing(_) => match temper {
            Sleepy => &[
                "Working on it. I'll nap when it's done.",
                "Walking helps me stay awake. Mostly.",
                "Nearly there. Or I'm dreaming it. One of those.",
                "Carry, yawn, carry, yawn.",
            ],
            Nosy => &[
                "I'm watching every file go in.",
                "Ooh, that one had a funny name.",
                "So that's what's inside!",
                "I'm reading along. No spoilers.",
            ],
            Brave => &[
                "Stand back. I've got this.",
                "One file at a time. No file left behind.",
                "Heavy lifting. My favourite kind.",
                "You rest. I'll march.",
            ],
            Chatty => &[
                "Nearly there! Well, nearly nearly.",
                "I'll keep you company while it loads! So! Hi!",
                "Step, step, turn! Step, step, turn!",
                "This is exciting! Is this exciting? I'm excited!",
            ],
            Gremlin => &[
                "Installing. I'm hardly touching it.",
                "If I press the line it doesn't go faster. I checked.",
                "I'm supervising. With my feet.",
                "One for you, one for... also you. Fine.",
            ],
        },
        Mood::FriendIn => match temper {
            Sleepy => &[
                "{who} just came in. {pal} woke me up to say hi.",
                "{who}'s here. I waved with my eyes closed.",
                "{who} came in. {pal} brought a blanket. Good {pal}.",
                "Oh, {who}! I'd get up, but {pal} is sitting on my foot.",
            ],
            Nosy => &[
                "{who} just came in. {pal} is already telling me everything.",
                "{who}'s here! What are they up to? Let's go and see.",
                "{who} just came in. {pal} has snow on one side only. Interesting.",
                "That's {who} at the door! I knew it before they knocked.",
            ],
            Brave => &[
                "{who} just came in. I let {pal} past. This time.",
                "{who}'s here. {pal} knew the password. There isn't one.",
                "{who} just came in. Reinforcements!",
                "{who} and {pal} reporting for duty.",
            ],
            Chatty => &[
                "{who} just came in! {pal} and I have so much to talk about!",
                "{who}'s here! {who}'s here! {pal} too!",
                "{who} just came in! Say hi! I said it eight times!",
                "It's {who}! And {pal}! It's a party now!",
            ],
            Gremlin => &[
                "{who} just came in. {pal} and I are up to nothing.",
                "{who}'s here. {pal} and I need five minutes. And some rope.",
                "{who} just came in. Quick, {pal}, look innocent.",
                "{who}'s here! {pal} owes me a fish.",
            ],
        },
        Mood::ServerAsleep => match temper {
            Sleepy => &[
                "The server's asleep. Good idea. Your packs still work.",
                "The server's napping. I respect that. Your packs still work.",
                "Sleeping server. It snores in blue. Your packs still work.",
            ],
            Nosy => &[
                "I checked: the server's asleep. Your packs still work.",
                "The server's asleep. I listened at the door. Your packs still work.",
                "What do servers dream about? It's asleep. Your packs still work.",
            ],
            Brave => &[
                "The server's asleep. I'll keep watch. Your packs still work.",
                "Server's down for the night. I'm not. Your packs still work.",
                "I'm holding the lantern till the server wakes. Your packs still work.",
            ],
            Chatty => &[
                "Shh, the server's asleep. Your packs still work, though!",
                "The server's asleep, so I'm whispering! Your packs still work!",
                "Server's asleep! More time for us! Your packs still work!",
            ],
            Gremlin => &[
                "The server's asleep. Wasn't me. Your packs still work.",
                "The server's asleep. I drew on it. Your packs still work.",
                "The server's asleep. We could move its shoes. Your packs still work.",
            ],
        },
        Mood::Broke => match temper {
            Sleepy => &[
                "Something broke. It woke me up. Shall we tell {owner}?",
                "That was a crash. I thought I dreamt it. Tell {owner}?",
                "Something broke. Let's tell {owner} and lie down.",
            ],
            Nosy => &[
                "Something broke. I looked, and I think {owner} should too.",
                "Something broke. I have a few pieces here. Shall we show {owner}?",
                "Hm. That didn't work. {owner} will want to know why. Tell them?",
            ],
            Brave => &[
                "Something broke. I'm not scared. Shall we tell {owner}?",
                "Something broke. It's not your fault. Shall we tell {owner}?",
                "That one got past me. Let's call {owner} in.",
            ],
            Chatty => &[
                "Oh no, something broke. Let's tell {owner}!",
                "It broke! It's okay! It happens! Shall we tell {owner}?",
                "Uh-oh! {owner} can fix this! Shall we tell them?",
            ],
            Gremlin => &[
                "Something broke. This time it really wasn't me. Tell {owner}?",
                "Something broke, and I have an alibi. Shall we tell {owner}?",
                "I heard a crunch. Not my crunch. Tell {owner}?",
            ],
        },
        // `talk` has the words; this is for when it has none.
        Mood::UpToDate => &["All up to date."],
    }
}

fn packs(n: usize) -> String {
    const WORDS: [&str; 9] = [
        "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    ];
    match n {
        1 => "A pack".to_owned(),
        2..=10 => format!("{} packs", WORDS[n - 2]),
        _ => format!("{n} packs"),
    }
}

/// How the player judges a banana is how their buddy judges everything.
#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Dry,
    Thrilled,
}

impl Tone {
    fn of(answers: &Answers) -> Option<Tone> {
        if answers.tough_critic() {
            Some(Tone::Dry)
        } else {
            answers.easy_to_please().then_some(Tone::Thrilled)
        }
    }
}

/// 10 PM to 4 AM: night owls are up, early birds are not.
pub fn is_night(hour: u16) -> bool {
    !(4..22).contains(&hour)
}

/// What it says until it has its aura (`needs_aura`).
pub const MISSING: &str = "I think I'm missing something.";

/// Its first words, to somebody who answered: a night owl says so.
pub fn first_words(b: &Buddy, answers: &Answers) -> String {
    if !answers.night_owl() {
        return first_impression(b);
    }
    match b.temper {
        Temper::Sleepy => "\"You're up too? Then I'll nap in the daytime.\"",
        Temper::Nosy => "\"You're up too? Good. What are we looking at?\"",
        Temper::Brave => "\"You're up too? Good. I'll take the first watch.\"",
        Temper::Chatty => "\"You're up too? Good. I have so much to tell you.\"",
        Temper::Gremlin => "\"You're up too? Good. Nobody will see us.\"",
    }
    .to_owned()
}

/// The line under its tags when it steps out of the ice.
pub fn first_impression(b: &Buddy) -> String {
    let name = b.species.in_words();
    let article = if matches!(b.species, Species::Fox) {
        "An"
    } else {
        "A"
    };
    let what = match b.temper {
        Temper::Sleepy => "It is already looking for somewhere to nap.",
        Temper::Nosy => "It has already looked in your Downloads folder.",
        Temper::Brave => "It walked in like it owns the place.",
        Temper::Chatty => "It has a lot to tell you, and it has already started.",
        Temper::Gremlin => "It has already pressed a button. Nobody knows which.",
    };
    format!("{article} {name}. {what}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::quiz::Grab;

    fn answers(banana: u8, hour: u8) -> Answers {
        Answers {
            pull: 0,
            banana,
            hour,
            grab: Grab::Hand,
            grab_ms: 1500,
        }
    }

    fn buddy(temper: Temper) -> Dressed {
        Dressed::plain(Buddy {
            temper,
            species: Species::Puffin,
            ..Buddy::of("x")
        })
    }

    #[test]
    fn the_boards_words() {
        let nosy = buddy(Temper::Nosy);
        assert_eq!(
            say(Mood::Update(2), &nosy, "Thomas", 0, ("", ""), None),
            "Two packs came in. Want me to carry them inside?"
        );
        assert_eq!(
            say(Mood::Update(1), &nosy, "Thomas", 0, ("", ""), None),
            "A pack came in. Want me to carry it inside?"
        );
        assert_eq!(
            first_impression(&nosy.buddy),
            "A puffin. It has already looked in your Downloads folder."
        );
    }

    #[test]
    fn every_temper_has_words_for_everything_and_they_fit() {
        for temper in Temper::ALL {
            let d = buddy(*temper);
            for mood in [
                Mood::UpToDate,
                Mood::Update(12),
                Mood::Installing(None),
                Mood::ServerAsleep,
                Mood::Broke,
                Mood::FriendIn,
            ] {
                for (pick, answers) in (0..4)
                    .flat_map(|p| [None, Some(answers(1, 0)), Some(answers(9, 5))].map(|a| (p, a)))
                {
                    let line = say(
                        mood,
                        &d,
                        "Thomas",
                        pick,
                        ("Thomas", "Biscuit"),
                        answers.as_ref(),
                    );
                    assert!(!line.contains('{'), "{line}");
                    assert!(line.len() <= 88, "too long for its tag: {line}");
                }
            }
        }
    }

    #[test]
    fn the_answers_tint_how_it_talks() {
        let d = buddy(Temper::Nosy);
        let says = |banana| {
            let a = answers(banana, 2);
            (0..12)
                .map(|pick| say(Mood::Update(2), &d, "Thomas", pick, ("", ""), Some(&a)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(says(2).contains("seen better") && says(11).contains("Best day"));
        assert!(!says(5).contains("better") && !says(5).contains("Best"));
        assert!(says(2).contains("read the label"), "its temper still shows");
        assert_eq!(
            [21, 22, 0, 3, 4].map(is_night),
            [false, true, true, true, false]
        );
        assert_eq!(
            first_words(&buddy(Temper::Chatty).buddy, &answers(2, 5)),
            "\"You're up too? Good. I have so much to tell you.\""
        );
        assert_eq!(
            first_words(&d.buddy, &answers(2, 2)),
            first_impression(&d.buddy)
        );
    }
}

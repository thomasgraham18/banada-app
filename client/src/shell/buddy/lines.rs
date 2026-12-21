//! What the buddy says. Its temper picks the words, its mood what they are
//! about. Short and plain: the player must be able to act on them.
//!
//! In the texts: `{Packs}` "Two packs" or "A pack", `{them}` "them" or "it",
//! `{owner}` who runs the server, `{who}` and `{pal}` a friend and their buddy.

use banada_core::{
    buddy::{Buddy, Species, Stage, Temper},
    quiz::Answers,
};
use banada_ui::buddy::Dressed;

use super::Mood;

/// Its words right now. `day` picks among several, so they stay the same
/// all day instead of changing while being read.
///
/// `visitor`: who came in, and their buddy's name (for `Mood::FriendIn`).
/// `answers` and the `hour` it is tint how it talks.
pub fn say(mood: Mood, d: &Dressed, owner: &str, day: u32, visitor: (&str, &str), answers: Option<&Answers>, hour: u16) -> String {
    use Temper::*;
    let temper = d.buddy.temper;
    let tone = answers.and_then(Tone::of);
    let line = match mood {
        // Every other day, so its temper still shows.
        Mood::Update(_) if tone.is_some() && day.is_multiple_of(2) => match tone {
            Some(Tone::Dry) => "{Packs} came in. I've seen better boxes. Shall I carry {them} inside?",
            _ => "{Packs} came in! Best day ever! Shall I carry {them} inside?",
        },
        Mood::Update(_) => match temper {
            Sleepy => "{Packs} came in while I napped. Want me to carry {them} inside?",
            Nosy => "{Packs} came in. Want me to carry {them} inside?",
            Brave => "{Packs} came in. I can carry {them} inside all by myself. Shall I?",
            Chatty => "{Packs} came in! I've been waiting to tell you. Shall I carry {them} inside?",
            Gremlin => "{Packs} came in. I only chewed one corner. Want me to carry {them} inside?",
        },
        Mood::Installing(_) => match temper {
            Sleepy => "Working on it. I'll nap when it's done.",
            Nosy => "I'm watching every file go in.",
            Brave => "Stand back. I've got this.",
            Chatty => "Nearly there! Well, nearly nearly.",
            Gremlin => "Installing. I'm hardly touching it.",
        },
        Mood::FriendIn => match temper {
            Sleepy => "{who} just came in. {pal} woke me up to say hi.",
            Nosy => "{who} just came in. {pal} is already telling me everything.",
            Brave => "{who} just came in. I let {pal} past. This time.",
            Chatty => "{who} just came in! {pal} and I have so much to talk about!",
            Gremlin => "{who} just came in. {pal} and I are up to nothing.",
        },
        Mood::ServerAsleep => match temper {
            Sleepy => "The server's asleep. Good idea. Your packs still work.",
            Nosy => "I checked: the server's asleep. Your packs still work.",
            Brave => "The server's asleep. I'll keep watch. Your packs still work.",
            Chatty => "Shh, the server's asleep. Your packs still work, though!",
            Gremlin => "The server's asleep. Wasn't me. Your packs still work.",
        },
        Mood::Broke => match temper {
            Sleepy => "Something broke. It woke me up. Shall we tell {owner}?",
            Nosy => "Something broke. I looked, and I think {owner} should too.",
            Brave => "Something broke. I'm not scared. Shall we tell {owner}?",
            Chatty => "Oh no, something broke. Let's tell {owner}!",
            Gremlin => "Something broke. This time it really wasn't me. Tell {owner}?",
        },
        Mood::UpToDate => {
            let lines = match answers {
                Some(a) if is_night(hour) && a.night_owl() => NIGHT_OWL.to_vec(),
                Some(a) if is_night(hour) && a.early_bird() => EARLY_BIRD.to_vec(),
                _ => idle(temper, d.stage, tone),
            };
            lines[day as usize % lines.len()]
        }
    };
    let n = if let Mood::Update(n) = mood { n } else { 0 };
    line.replace("{Packs}", &packs(n)).replace("{them}", if n == 1 { "it" } else { "them" }).replace("{owner}", owner).replace("{who}", visitor.0).replace("{pal}", visitor.1)
}

fn packs(n: usize) -> String {
    const WORDS: [&str; 9] = ["Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];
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

const NIGHT_OWL: [&str; 4] = [
    "You're up too? Good. I like it quiet.",
    "Everyone's asleep. The igloo is ours.",
    "This is my best hour. Yours too, I noticed.",
    "The stars are out. All up to date down here.",
];
const EARLY_BIRD: [&str; 3] = ["Yaaawn. Isn't it bedtime?", "Mm. Can this wait for the sunrise?", "I'm up at dawn, you know. Yawn."];

/// What it says until it has its aura (`BuddyUi::needs_aura`).
pub const MISSING: &str = "I think I'm missing something.";

/// Small talk, when it is woken up and nothing needs doing. Older buddies
/// have more to say.
fn idle(temper: Temper, stage: Stage, tone: Option<Tone>) -> Vec<&'static str> {
    use Temper::*;
    let mut lines: Vec<&str> = match temper {
        Sleepy => vec!["Mm? All up to date. Back to sleep.", "I was only resting my eyes.", "Five more minutes."],
        Nosy => vec!["All up to date. I looked twice.", "What are you clicking on?", "I read the changelog. Did you?"],
        Brave => vec!["All quiet. I scared the bugs off.", "I'm guarding the door.", "Nothing gets past me."],
        Chatty => vec!["Oh, hi! Everything's up to date!", "I was just about to call you.", "Guess what? Nothing's wrong!"],
        Gremlin => vec!["All up to date. I touched nothing.", "What does this button do?", "I hid a fish somewhere in here."],
    };
    match tone {
        Some(Tone::Dry) => lines.extend(["All up to date. It'll do.", "I've rated this igloo. Two out of ten.", "Nothing broke. How thrilling."]),
        Some(Tone::Thrilled) => lines.extend(["All up to date! This is the best igloo!", "You're here! Ten out of ten!", "Look at that button! What a button!"]),
        None => {}
    }
    if stage >= Stage::Grown {
        lines.extend(match temper {
            Sleepy => ["I've napped in every corner of this igloo.", "I dreamt we had no updates. We don't."],
            Nosy => ["I know where all your packs live now.", "I counted the bricks. There's one missing."],
            Brave => ["I once stared down an icicle. It melted.", "Remember when I fit in an ice cube?"],
            Chatty => ["We've known each other ages now!", "I have so many stories about this door."],
            Gremlin => ["I'm fully grown and still not in charge. Yet.", "The fish is still hidden. You'll smell it."],
        });
    }
    if stage == Stage::Elder {
        lines.push("Did you see? My aura got brighter. It comes with age.");
        lines.push("I've been here for hundreds of days. Best igloo I know.");
    }
    lines
}

/// Who it is, in a sentence, for its page.
pub fn nature(b: &Buddy) -> &'static str {
    match b.temper {
        Temper::Sleepy => "Sleepy by nature: best left lying where it is.",
        Temper::Nosy => "Nosy by nature: it reads everything you do.",
        Temper::Brave => "Brave by nature: nothing gets past it.",
        Temper::Chatty => "Chatty by nature: it always has news.",
        Temper::Gremlin => "A gremlin by nature: whatever it was, it wasn't it.",
    }
}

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
    let name = b.species.label().to_lowercase();
    let article = if matches!(b.species, Species::Fox) { "An" } else { "A" };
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
        Answers { pull: 0, banana, hour, grab: Grab::Hand, grab_ms: 1500 }
    }

    fn buddy(temper: Temper) -> Dressed {
        Dressed::plain(Buddy { temper, species: Species::Puffin, ..Buddy::of("x") })
    }

    #[test]
    fn the_boards_words() {
        let nosy = buddy(Temper::Nosy);
        assert_eq!(say(Mood::Update(2), &nosy, "Thomas", 1, ("", ""), None, 12), "Two packs came in. Want me to carry them inside?");
        assert_eq!(say(Mood::Update(1), &nosy, "Thomas", 1, ("", ""), None, 12), "A pack came in. Want me to carry it inside?");
        assert_eq!(first_impression(&nosy.buddy), "A puffin. It has already looked in your Downloads folder.");
    }

    #[test]
    fn every_temper_has_words_for_everything_and_they_fit() {
        for temper in Temper::ALL {
            let d = Dressed { stage: Stage::Elder, ..buddy(*temper) };
            for mood in [Mood::UpToDate, Mood::Update(12), Mood::Installing(None), Mood::ServerAsleep, Mood::Broke, Mood::FriendIn] {
                for (day, hour, answers) in (0..11).flat_map(|day| {
                    let all = [None, Some(answers(1, 0)), Some(answers(9, 5))];
                    all.into_iter().flat_map(move |a| [(day, 12, a), (day, 23, a)])
                }) {
                    let line = say(mood, &d, "Thomas", day, ("Thomas", "Biscuit"), answers.as_ref(), hour);
                    assert!(!line.contains('{'), "{line}");
                    assert!(line.len() <= 88, "too long for its tag: {line}");
                }
            }
        }
    }

    #[test]
    fn it_has_more_to_say_with_age() {
        let count = |s| idle(Temper::Brave, s, None).len();
        assert!(count(Stage::Hatchling) < count(Stage::Grown) && count(Stage::Grown) < count(Stage::Elder));
    }

    #[test]
    fn the_answers_tint_how_it_talks() {
        let d = buddy(Temper::Nosy);
        let says = |mood, banana, hour, clock| {
            let a = answers(banana, hour);
            (0..12).map(|day| say(mood, &d, "Thomas", day, ("", ""), Some(&a), clock)).collect::<Vec<_>>().join(" ")
        };
        assert!(says(Mood::UpToDate, 2, 2, 12).contains("Two out of ten"));
        assert!(says(Mood::UpToDate, 11, 2, 12).contains("Ten out of ten"));
        assert!(says(Mood::Update(2), 2, 2, 12).contains("seen better"));
        let fair = says(Mood::Update(2), 5, 2, 12);
        assert!(!fair.contains("better") && !fair.contains("Best"));
        // Up all night, or yawning. In daylight neither.
        assert!(says(Mood::UpToDate, 5, 4, 23).contains("up too"));
        assert!(says(Mood::UpToDate, 5, 0, 3).contains("Yaaawn"));
        assert!(!says(Mood::UpToDate, 5, 4, 4).contains("up too"));
        assert_eq!([21, 22, 0, 3, 4].map(is_night), [false, true, true, true, false]);
        assert_eq!(first_words(&buddy(Temper::Chatty).buddy, &answers(2, 5)), "\"You're up too? Good. I have so much to tell you.\"");
        assert_eq!(first_words(&d.buddy, &answers(2, 2)), first_impression(&d.buddy));
    }
}
